"""Ephemeral local inference and application-owned training lifecycle."""
from __future__ import annotations

import asyncio
from concurrent.futures import ThreadPoolExecutor
from dataclasses import dataclass
from datetime import datetime
import logging
from time import perf_counter
import warnings

import numpy as np
import pandas as pd
from sklearn.exceptions import ConvergenceWarning
from threadpoolctl import threadpool_limits

from src.modules.finance.models import Account, Category
from src.modules.finance.services.category_model import build_pipeline, calendar_date, make_features, time_decay_weights
from src.platform.dates import local_timezone

logger = logging.getLogger('cashcompass.category_model')
TRAINING_HOUR = 3


@dataclass
class RecommendationResult:
    category_id: int | None = None
    category_label: str = ''
    rationale: str = ''

    @property
    def has_recommendation(self) -> bool:
        return self.category_id is not None and bool(self.category_label)


def training_frame(records):
    """Apply the notebook's transaction validity rules to a database snapshot."""
    valid = []
    for record in records:
        try:
            occurred_at = calendar_date(record['occurred_at'])
        except (ValueError, TypeError, OverflowError):
            continue
        amount = record['amount_cents']
        if isinstance(amount, bool) or not isinstance(amount, int) or not -(2**63) <= amount < 2**63:
            continue
        if not isinstance(record['label'], str) or record['account_type'] != 'expenses':
            continue
        if not all(isinstance(record[key], str) and record[key] for key in ('account_id', 'category_id')):
            continue
        valid.append({**record, 'occurred_at': occurred_at})
    return pd.DataFrame(valid, columns=[
        'transaction_id', 'occurred_at', 'label', 'amount_cents', 'account_id', 'account_type', 'category_id'])


def train_model(records):
    rows = training_frame(records)
    categories = rows.category_id.nunique()
    if categories < 2:
        return None, len(rows), categories
    model = build_pipeline()
    with warnings.catch_warnings():
        warnings.simplefilter('error', ConvergenceWarning)
        model.fit(make_features(rows), rows.category_id,
                  classifier__sample_weight=time_decay_weights(rows, 150))
    probabilities = model.predict_proba(make_features(rows.iloc[:1]))
    if not np.isfinite(probabilities).all() or not np.allclose(probabilities.sum(axis=1), 1):
        raise ValueError('Invalid model probabilities.')
    return model, len(rows), categories


class CategoryRecommendationService:
    def __init__(self, snapshot_loader=None, *, trainer=train_model, clock=None):
        self._snapshot_loader = snapshot_loader or (lambda: [])
        self._trainer = trainer
        self._clock = clock or (lambda: datetime.now(local_timezone()))
        self._model = None
        self._generation = 0
        self._fit_lock = asyncio.Lock()
        self._executor = ThreadPoolExecutor(max_workers=1, thread_name_prefix='category-training')
        self._tasks = set()
        self._scheduler = None
        self._limits = None
        self._closed = False
        self._last_nightly_date = None

    @property
    def is_enabled(self):
        # Keep HTMX anchors active during cold start so an existing form can recover.
        return True

    @property
    def is_ready(self):
        return self._model is not None

    def _spawn(self, coroutine):
        task = asyncio.create_task(coroutine)
        self._tasks.add(task)
        task.add_done_callback(self._tasks.discard)
        return task

    async def start(self):
        self._limits = threadpool_limits(limits=4)
        now = self._clock()
        if now.hour >= TRAINING_HOUR:
            self._last_nightly_date = now.date()
        self._spawn(self.retrain())
        self._scheduler = asyncio.create_task(self._schedule())

    def invalidate(self):
        self._generation += 1
        self._model = None

    def rebuild(self):
        """Call on the application loop after a successful restore or reset."""
        self.invalidate()
        return self._spawn(self.retrain())

    async def retrain(self):
        generation = self._generation
        async with self._fit_lock:
            if self._closed or generation != self._generation:
                return False
            started = perf_counter()
            try:
                def fit():
                    return self._trainer(self._snapshot_loader())
                model, row_count, category_count = await asyncio.get_running_loop().run_in_executor(self._executor, fit)
                if self._closed or generation != self._generation:
                    return False
                self._model = model
                logger.info('Category training status=%s rows=%d categories=%d duration_seconds=%.3f',
                            'ready' if model is not None else 'insufficient_data',
                            row_count, category_count, perf_counter() - started)
                return model is not None
            except Exception as exc:
                # Exception messages may include training text; record only the type.
                logger.error('Category training failed error_type=%s duration_seconds=%.3f',
                             type(exc).__name__, perf_counter() - started)
                return False

    async def nightly_tick(self):
        now = self._clock()
        if now.hour >= TRAINING_HOUR and self._last_nightly_date != now.date():
            self._last_nightly_date = now.date()
            await self.retrain()

    async def _schedule(self):
        while True:
            await self.nightly_tick()
            await asyncio.sleep(30)

    async def stop(self):
        self._closed = True
        if self._scheduler is not None:
            self._scheduler.cancel()
            await asyncio.gather(self._scheduler, return_exceptions=True)
        await asyncio.gather(*self._tasks, return_exceptions=True)
        # Cancelling the scheduler cannot stop its running worker thread; join it here.
        await asyncio.to_thread(self._executor.shutdown, wait=True)
        if self._limits is not None:
            self._limits.restore_original_limits()
        self._model = None

    def recommend_category(self, date: str, amount_cents: int, label: str,
                           categories: list[Category], account: Account | None = None):
        model = self._model  # Immutable fitted pipeline for this entire request.
        if model is None or account is None or account.account_type != 'expenses' or not account.uid:
            return RecommendationResult()
        if not isinstance(label, str) or not label.strip() or isinstance(amount_cents, bool) or not isinstance(amount_cents, int):
            return RecommendationResult()
        if amount_cents == 0 or not -(2**63) <= amount_cents < 2**63:
            return RecommendationResult()
        try:
            occurred_at = calendar_date(date)
        except (ValueError, TypeError, OverflowError):
            return RecommendationResult()
        try:
            rows = pd.DataFrame([dict(occurred_at=occurred_at, label=label, amount_cents=amount_cents,
                                      account_id=account.uid, account_type=account.account_type)])
            probabilities = model.predict_proba(make_features(rows))[0]
            allowed = {category.uid: category for category in categories if category.uid}
            for index in np.argsort(-probabilities, kind='stable'):
                category = allowed.get(model.classes_[index])
                if category is not None:
                    return RecommendationResult(category_id=category.id, category_label=category.label)
        except Exception as exc:
            logger.error('Category inference failed error_type=%s', type(exc).__name__)
        return RecommendationResult()
