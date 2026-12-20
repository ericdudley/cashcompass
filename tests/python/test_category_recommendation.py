from __future__ import annotations

import asyncio
from datetime import datetime
import json
from pathlib import Path
import tempfile
import threading
import unittest
from unittest.mock import AsyncMock, patch
import warnings
from zoneinfo import ZoneInfo

import numpy as np
import pandas as pd
from fasthtml.common import fast_app, to_xml
from sklearn.exceptions import ConvergenceWarning
from starlette.testclient import TestClient

from src.modules.finance.components.transactions import transaction_form
from src.platform.db import Database
from src.platform.dev import register_dev_routes
from src.platform.layout import page_layout
from src.platform.module import ModuleRegistry
from src.modules.finance.models import Account, Category
from src.modules.finance.module import create_finance_module
from src.modules.finance.repository.account import AccountRepository
from src.modules.finance.repository.annual_income import AnnualIncomeRepository
from src.modules.finance.repository.budget import BudgetRepository
from src.modules.finance.repository.category import CategoryRepository
from src.modules.finance.repository.category_training import CategoryTrainingRepository
from src.modules.finance.repository.transaction import TransactionRepository
from src.modules.finance.routes import settings, transactions
from src.modules.finance.seed import reset_finance_tables, seed_if_empty
from src.modules.finance.services.account import AccountService
from src.modules.finance.services.annual_income import AnnualIncomeService
from src.modules.finance.services.backup import BackupService
from src.modules.finance.services.budget import BudgetService
from src.modules.finance.services.category import CategoryService
from src.modules.finance.services.category_model import build_pipeline, make_features, time_decay_weights
from src.modules.finance.services.category_recommendation import CategoryRecommendationService, train_model, training_frame
from src.modules.finance.services.transaction import TransactionService

ROOT = Path(__file__).resolve().parents[2]


class DatabaseFixture:
    def prepare(self):
        self.directory = tempfile.TemporaryDirectory()
        self.addCleanup(self.directory.cleanup)
        self.path = Path(self.directory.name) / 'cashcompass.db'
        self.db = Database(str(self.path))
        self.addCleanup(self.db.conn.close)
        self.db.run_migrations(str(ROOT / 'src/modules/finance/migrations'))
        seed_if_empty(self.db)
        self.snapshot = CategoryTrainingRepository(str(self.path)).snapshot
        self.account_repo = AccountRepository(self.db)
        self.category_repo = CategoryRepository(self.db)
        self.transaction_repo = TransactionRepository(self.db)
        self.accounts = AccountService(self.account_repo, self.transaction_repo)
        self.categories = CategoryService(self.category_repo, self.transaction_repo)
        self.txns = TransactionService(self.transaction_repo)
        self.incomes = AnnualIncomeService(AnnualIncomeRepository(self.db))
        self.budget_repo = BudgetRepository(self.db)
        self.budgets = BudgetService(self.txns, self.categories, self.budget_repo)
        self.backup = BackupService(self.db, self.account_repo, self.category_repo,
                                    self.transaction_repo, self.incomes.repo, self.budget_repo)
        self.account = next(a for a in self.accounts.list() if a.account_type == 'expenses')


class TrainingDataTests(DatabaseFixture, unittest.TestCase):
    def setUp(self):
        self.prepare()

    def test_database_snapshot_matches_export_features_weights_and_predictions(self):
        from notebooks.category_model import load_export
        # Archived history and credits are valid; non-expense and uncategorized rows aren't labels.
        self.db.execute('UPDATE accounts SET is_archived = 1 WHERE id = ?', [self.account.id])
        self.db.execute("UPDATE transactions SET amount = 1234, iso8601 = '2026-01-02T00:30:00+14:00' WHERE id = 1")
        self.db.commit()
        self.transaction_repo.create('2026-01-03', '2026_01_03', -1000, 'Reconciliation',
                                     1, 'Checking', 1, 'Groceries')
        self.transaction_repo.create('2026-01-03', '2026_01_03', -1000, 'Uncategorized',
                                     self.account.id, self.account.label, None, '')
        path = Path(self.directory.name) / 'backup.json'
        path.write_text(self.backup.export_backup_json())
        exported, *_ = load_export(path)
        exported = exported.loc[exported.category_id.notna()].sort_values('transaction_id').reset_index(drop=True)
        actual = training_frame(self.snapshot()).sort_values('transaction_id').reset_index(drop=True)
        pd.testing.assert_frame_equal(actual, exported)
        pd.testing.assert_frame_equal(make_features(actual), make_features(exported))
        np.testing.assert_array_equal(time_decay_weights(actual), time_decay_weights(exported))
        model, count, classes = train_model(self.snapshot())
        reference = build_pipeline().fit(make_features(exported), exported.category_id,
                                         classifier__sample_weight=time_decay_weights(exported))
        np.testing.assert_allclose(model.predict_proba(make_features(actual)),
                                   reference.predict_proba(make_features(actual)))
        self.assertEqual((count, classes), (3, 3))

    def test_validation_and_insufficient_history(self):
        row = self.snapshot()[0]
        invalid = [{**row, **change} for change in [
            {'occurred_at': 'bad'}, {'amount_cents': True}, {'amount_cents': 2**63},
            {'label': None}, {'account_id': None}, {'category_id': None}, {'account_type': 'net_worth'}]]
        self.assertEqual(len(training_frame([row, *invalid])), 1)
        self.assertIsNone(train_model([])[0])
        self.assertIsNone(train_model([row])[0])

    def test_nonconverged_model_is_rejected(self):
        class Nonconverged:
            def fit(self, *args, **kwargs):
                warnings.warn('not converged', ConvergenceWarning)
        with patch('src.modules.finance.services.category_recommendation.build_pipeline', return_value=Nonconverged()):
            with self.assertRaises(ConvergenceWarning):
                train_model(self.snapshot())


class LocalModelTests(DatabaseFixture, unittest.IsolatedAsyncioTestCase):
    async def asyncSetUp(self):
        self.prepare()
        self.service = CategoryRecommendationService(self.snapshot)
        self.addAsyncCleanup(self.service.stop)

    async def test_local_inference_validates_accounts_and_uses_current_category_identity(self):
        self.assertTrue(self.service.is_enabled)
        self.assertFalse(self.service.is_ready)
        args = ('2026-04-01', -5432, 'Weekly shop', self.categories.list())
        self.assertFalse(self.service.recommend_category(*args, self.account).has_recommendation)
        self.assertTrue(await self.service.retrain())
        result = self.service.recommend_category(*args, self.account)
        self.assertEqual(result.category_label, 'Groceries')
        grocery = next(c for c in self.categories.list() if c.label == 'Groceries')
        remapped = [Category(id=99, uid=grocery.uid, label='Renamed groceries')]
        result = self.service.recommend_category(*args[:3], remapped, self.account)
        self.assertEqual((result.category_id, result.category_label), (99, 'Renamed groceries'))
        self.assertFalse(self.service.recommend_category(*args[:3], [], self.account).has_recommendation)
        for account in [None, Account(id=1, uid='savings', account_type='net_worth')]:
            self.assertFalse(self.service.recommend_category(*args, account).has_recommendation)
        for date, amount, label in [('', -1, 'shop'), ('bad', -1, 'shop'), ('2026-04-01', 0, 'shop'),
                                    ('2026-04-01', 2**63, 'shop'), ('2026-04-01', -1, '')]:
            self.assertFalse(self.service.recommend_category(date, amount, label, args[3], self.account).has_recommendation)
        # An expense account absent from training is supported by handle_unknown='ignore'.
        new_account = Account(id=40, uid='new-expenses', account_type='expenses')
        self.assertTrue(self.service.recommend_category(*args, new_account).has_recommendation)

    async def test_atomic_replacement_and_failed_fit_keep_previous_model(self):
        await self.service.retrain()
        old_model = self.service._model
        started, release = threading.Event(), threading.Event()
        replacement = object()
        def blocking(records):
            started.set()
            if not release.wait(5):
                raise TimeoutError()
            return replacement, 3, 3
        self.service._trainer = blocking
        task = asyncio.create_task(self.service.retrain())
        try:
            self.assertTrue(await asyncio.to_thread(started.wait, 2))
            self.assertIs(self.service._model, old_model)
        finally:
            release.set()
        self.assertTrue(await task)
        self.assertIs(self.service._model, replacement)
        def failing(records):
            raise RuntimeError('private transaction description')
        self.service._trainer = failing
        with self.assertLogs('cashcompass.category_model', level='ERROR') as logs:
            self.assertFalse(await self.service.retrain())
        self.assertNotIn('private transaction', '\n'.join(logs.output))
        self.assertIs(self.service._model, replacement)

    async def test_invalidation_discards_old_fit_and_serializes_replacement(self):
        started, release = threading.Event(), threading.Event()
        calls = []
        old, new = object(), object()
        def trainer(records):
            calls.append(1)
            if len(calls) == 1:
                started.set()
                if not release.wait(5):
                    raise TimeoutError()
                return old, 3, 3
            return new, 3, 3
        self.service._trainer = trainer
        task = asyncio.create_task(self.service.retrain())
        try:
            self.assertTrue(await asyncio.to_thread(started.wait, 2))
            rebuilt = self.service.rebuild()
            await asyncio.sleep(0)
            self.assertEqual(len(calls), 1)
            self.assertFalse(self.service.is_ready)
        finally:
            release.set()
        self.assertFalse(await task)
        self.assertTrue(await rebuilt)
        self.assertIs(self.service._model, new)

    async def test_timezone_nightly_schedule_once_per_local_day_and_dst(self):
        zone = ZoneInfo('America/Los_Angeles')
        now = [datetime(2026, 10, 31, 2, 59, tzinfo=zone)]
        self.service._clock = lambda: now[0]
        self.service.retrain = AsyncMock(return_value=True)
        await self.service.nightly_tick()
        self.service.retrain.assert_not_awaited()
        now[0] = datetime(2026, 10, 31, 3, 0, tzinfo=zone)
        await self.service.nightly_tick()
        await self.service.nightly_tick()
        self.assertEqual(self.service.retrain.await_count, 1)
        # DST fallback changes UTC offset; still only one attempt on the next local date.
        now[0] = datetime(2026, 11, 1, 3, 0, tzinfo=zone)
        await self.service.nightly_tick()
        await self.service.nightly_tick()
        self.assertEqual(self.service.retrain.await_count, 2)

    async def test_startup_is_background_and_after_three_does_not_duplicate(self):
        self.service._clock = lambda: datetime(2026, 3, 8, 4, tzinfo=ZoneInfo('America/Los_Angeles'))
        self.service.retrain = AsyncMock(return_value=True)
        await self.service.start()
        await asyncio.sleep(0)
        await self.service.nightly_tick()
        self.assertEqual(self.service.retrain.await_count, 1)

    async def test_empty_history_clears_old_model(self):
        await self.service.retrain()
        self.assertTrue(self.service.is_ready)
        self.service._snapshot_loader = lambda: []
        self.assertFalse(await self.service.retrain())
        self.assertFalse(self.service.is_ready)

    async def test_startup_returns_before_fit_and_shutdown_joins_worker(self):
        started, release = threading.Event(), threading.Event()
        def blocking(records):
            started.set()
            if not release.wait(5):
                raise TimeoutError()
            return object(), 3, 3
        self.service._trainer = blocking
        await self.service.start()
        try:
            self.assertTrue(await asyncio.to_thread(started.wait, 2))
            self.assertFalse(self.service.is_ready)
            stopping = asyncio.create_task(self.service.stop())
            await asyncio.sleep(0.01)
            self.assertFalse(stopping.done())
        finally:
            release.set()
        await stopping
        self.assertFalse(self.service.is_ready)
        self.assertFalse(await self.service.retrain())


class RecommendationRoutesTests(DatabaseFixture, unittest.TestCase):
    def setUp(self):
        self.prepare()
        self.service = CategoryRecommendationService(self.snapshot)
        app, rt = fast_app(secret_key='test', htmx=False,
                           on_startup=[self.service.start], on_shutdown=[self.service.stop])
        registry = ModuleRegistry()
        finance_mod = registry.add(create_finance_module())
        render_page = lambda active_nav, *content, title=None: page_layout(registry, finance_mod, active_nav, *content, title=title)
        async def _reset(target_db):
            reset_finance_tables(target_db)
            await self.service.rebuild()
        registry.add_reset_hook(_reset)
        transactions.register(rt, self.txns, self.accounts, self.categories, self.service, render_page)
        register_dev_routes(rt, self.db, registry, True)
        settings.register(rt, self.accounts, self.categories, self.txns, self.incomes,
                          self.backup, self.budgets, True, render_page, self.service)
        self.client = self.enterContext(TestClient(app))
        self.client.post('/dev/reset')  # Waits for a real local fit.

    def suggest(self, **overrides):
        values = dict(date='2026-04-01', amount='54.32', amount_mode='debit', label='Weekly shop',
                      account_id=str(self.account.id), category_id='0')
        return self.client.post('/finance/partials/transactions/recommend-category', data={**values, **overrides})

    def test_route_suggests_and_suppresses_selected_and_invalid_accounts(self):
        response = self.suggest()
        self.assertEqual(response.status_code, 200)
        self.assertIn('Groceries', response.text)
        self.assertIn('Suggested:', response.text)
        for values in [dict(category_id='1'), dict(account_id=''), dict(account_id='999'),
                       dict(account_id='1'), dict(date='bad'), dict(label='')]:
            with self.subTest(values=values):
                self.assertNotIn('transaction-category-apply', self.suggest(**values).text)

    def test_restore_and_reset_rebuild_without_reusing_old_labels(self):
        payload = self.backup.export_backup()
        for category in payload['categories']:
            if category['label'] == 'Groceries':
                category['label'] = 'Food renamed'
        generation = self.service._generation
        response = self.client.post('/finance/settings/import/backup', files={
            'file': ('backup.json', json.dumps(payload), 'application/json')}, follow_redirects=False)
        self.assertEqual(response.status_code, 303)
        self.assertGreater(self.service._generation, generation)
        # The restore fit can still be running; it must never render the old label.
        self.assertNotIn('>Groceries<', self.suggest().text)
        self.client.post('/finance/settings/reset-database', follow_redirects=False)
        self.assertFalse(self.service.is_ready)
        self.assertNotIn('transaction-category-apply', self.suggest().text)

    def test_failed_restore_does_not_invalidate_and_form_sends_account(self):
        generation = self.service._generation
        self.client.post('/finance/settings/import/backup', files={'file': ('bad.json', '{}', 'application/json')})
        self.assertEqual(self.service._generation, generation)
        html = to_xml(transaction_form(accounts=[self.account], categories=self.categories.list(),
                                       today='2026-04-01', last_account_id=self.account.id,
                                       account_type='expenses', ai_enabled=True))
        self.assertIn("select[name='account_id']", html)
        hidden = to_xml(transaction_form(accounts=[], categories=[], today='2026-04-01',
                                         last_account_id=0, account_type='expenses', ai_enabled=False))
        self.assertNotIn('data-testid="transaction-category-recommendation"', hidden)
