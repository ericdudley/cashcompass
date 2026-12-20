"""Optional notebook checks: install requirements-notebooks.txt before running."""
from datetime import date
import json
from pathlib import Path
import tempfile
import sys
import unittest

import nbformat
from nbclient import NotebookClient
import numpy as np


ROOT = Path(__file__).resolve().parents[2]
NOTEBOOK = ROOT / 'notebooks/category_prediction.ipynb'
sys.path.insert(0, str(ROOT / 'notebooks'))
from category_backtesting import compare_backtests, description_key, run_backtest


def synthetic_export():
    transactions = []
    for day in range(1, 11):
        for category, label in [('food', 'Grocery market'), ('travel', 'Train fare')]:
            transactions.append(dict(id=f'{day}-{category}', occurred_at=f'2026-01-{day:02}',
                                     label=label, amount_cents=-1000, account_id='checking', category_id=category))
    # The final period contains unseen text, an unseen account, and a test-only category.
    transactions.append(dict(id='rare', occurred_at='2026-01-10', label='holdoutonlytoken',
                             amount_cents=2500, account_id='new-account', category_id='gifts'))
    transactions.append(dict(id='unknown', occurred_at='2026-01-11', label='',
                             amount_cents=0, account_id='checking', category_id=None))
    return dict(format='cashcompass.backup', version=5,
                categories=[dict(id=key, label=label) for key, label in
                            [('food', 'Food'), ('travel', 'Travel'), ('gifts', 'Gifts')]],
                accounts=[dict(id=key, label=key, account_type='expenses') for key in ['checking', 'new-account']]
                + [dict(id='savings', label='Savings', account_type='net_worth')],
                transactions=transactions)


def definition_namespace():
    namespace = {}
    notebook = nbformat.read(NOTEBOOK, as_version=4)
    for cell in notebook.cells:
        if set(cell.metadata.get('tags', [])) & {'imports', 'definitions'}:
            exec(compile(cell.source, str(NOTEBOOK), 'exec'), namespace)
    return namespace


class CategoryPredictionTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.ns = definition_namespace()

    def setUp(self):
        self.directory = tempfile.TemporaryDirectory()
        self.addCleanup(self.directory.cleanup)
        self.path = Path(self.directory.name) / 'backup.json'

    def load(self, payload=None):
        self.path.write_text(json.dumps(synthetic_export() if payload is None else payload))
        return self.ns['load_export'](self.path)

    def test_loader_counts_invalid_rows_and_resolves_ids(self):
        payload = synthetic_export()
        base = payload['transactions'][0]
        payload['transactions'].extend([
            None,
            {**base, 'occurred_at': 'invalid'},
            {**base, 'amount_cents': True},
            {**base, 'label': None},
            {**base, 'category_id': 'deleted'},
            {**base, 'account_id': 'deleted'},
        ])
        rows, labels, accounts, counts = self.load(payload)
        self.assertEqual(labels['food'], 'Food')
        self.assertIn('checking', accounts)
        for reason in ['invalid_record', 'invalid_date', 'invalid_amount', 'invalid_description', 'unresolved_category']:
            self.assertEqual(counts[reason], 1)
        self.assertEqual(counts['missing_or_unknown_account'], 1)
        self.assertEqual(len(rows), 22)
        self.assertEqual(rows.category_id.isna().sum(), 1)

    def test_only_expenses_accounts_reach_training_and_preview(self):
        payload = synthetic_export()
        base = payload['transactions'][0]
        payload['transactions'].extend([
            {**base, 'id': 'reconciliation', 'account_id': 'savings', 'category_id': None},
            {**base, 'id': 'net-worth-labeled', 'account_id': 'savings'},
            {**base, 'id': 'missing-account', 'account_id': None},
            {**base, 'id': 'unknown-account', 'account_id': 'deleted'},
        ])
        rows, _, _, counts = self.load(payload)
        self.assertEqual(len(rows), 22)
        self.assertEqual(set(rows.account_type), {'expenses'})
        self.assertEqual(counts['non_expenses_account'], 2)
        self.assertEqual(counts['missing_or_unknown_account'], 2)
        self.assertEqual(counts['labeled'], 21)
        self.assertEqual(counts['uncategorized'], 1)
        self.assertNotIn('reconciliation', set(rows.transaction_id))

    def test_invalid_backup_and_duplicate_ids(self):
        for change in [{'version': 4}, {'format': 'other'}, {'transactions': {}},
                       {'categories': [{'id': 'x', 'label': 'A'}, {'id': 'x', 'label': 'B'}]}]:
            with self.subTest(change=change), self.assertRaises(ValueError):
                self.load({**synthetic_export(), **change})
        self.path.write_text('{')
        with self.assertRaisesRegex(ValueError, 'valid UTF-8 JSON'):
            self.ns['load_export'](self.path)
        with self.assertRaisesRegex(ValueError, 'Export not found'):
            self.ns['load_export'](self.path.parent / 'missing.json')

    def test_calendar_dates_preserve_written_date(self):
        self.assertEqual(self.ns['calendar_date']('2026-01-02T00:30:00+14:00'), date(2026, 1, 2))
        self.assertEqual(self.ns['calendar_date']('2026-01-02T23:00:00Z'), date(2026, 1, 2))

    def test_date_split_has_no_overlap(self):
        rows, _, _, _ = self.load()
        labeled = rows[rows.category_id.notna()]
        train, test = self.ns['chronological_split'](labeled)
        self.assertLess(train.occurred_at.max(), test.occurred_at.min())
        self.assertEqual(len(train) + len(test), len(labeled))
        self.assertEqual(set(test.category_id) - set(train.category_id), {'gifts'})
        self.assertEqual(len(train), 16)

    def test_split_errors_are_actionable(self):
        rows, _, _, _ = self.load()
        rows = rows[rows.category_id.notna()].copy()
        for fraction in [0, 1, -0.2]:
            with self.subTest(fraction=fraction), self.assertRaisesRegex(ValueError, 'between zero and one'):
                self.ns['chronological_split'](rows, fraction)
        same_day = rows.copy()
        same_day['occurred_at'] = date(2026, 1, 1)
        with self.assertRaisesRegex(ValueError, 'distinct dates'):
            self.ns['chronological_split'](same_day)
        rows['category_id'] = 'food'
        with self.assertRaisesRegex(ValueError, 'at least two categories'):
            self.ns['chronological_split'](rows)

    def test_pipeline_keeps_holdout_vocabulary_and_targets_out(self):
        rows, _, _, _ = self.load()
        train, test = self.ns['chronological_split'](rows[rows.category_id.notna()])
        make_features = self.ns['make_features']
        features = make_features(train)
        self.assertEqual(features.columns.tolist(), self.ns['FEATURE_COLUMNS'])
        changed = train.copy()
        changed['category_id'] = 'leak'
        changed['transaction_id'] = 'leak'
        changed['category_label'] = 'leak'
        changed['updated_at'] = 'leak'
        self.ns['pd'].testing.assert_frame_equal(features, make_features(changed))
        model = self.ns['build_pipeline']().fit(features, train.category_id)
        vocabulary = model.named_steps['features'].named_transformers_['text'].vocabulary_
        self.assertNotIn('holdoutonlytoken', vocabulary)
        self.assertTrue(np.isfinite(model.predict_proba(make_features(test))).all())
        self.assertEqual(set(model.classes_), {'food', 'travel'})
        self.assertIn('holdoutonlytoken', self.ns['build_pipeline']().fit(
            make_features(rows[rows.category_id.notna()]), rows.loc[rows.category_id.notna(), 'category_id']
        ).named_steps['features'].named_transformers_['text'].vocabulary_)

    def test_selected_model_uses_word_and_character_features_without_mutation(self):
        rows, _, _, _ = self.load()
        train, test = self.ns['chronological_split'](rows[rows.category_id.notna()])
        original = rows.copy(deep=True)
        model = self.ns['build_pipeline']().fit(self.ns['make_features'](train), train.category_id)
        transforms = model.named_steps['features'].named_transformers_
        self.assertNotIn('holdoutonlytoken', transforms['text'].vocabulary_)
        self.assertNotIn('holdo', transforms['characters'].vocabulary_)
        self.assertEqual(transforms['characters'].ngram_range, (3, 5))
        self.assertEqual(transforms['characters'].max_features, 30_000)
        self.assertEqual(model.named_steps['classifier'].C, 3.0)
        self.assertEqual(model.named_steps['features'].transformer_weights, {'characters': 1.0})
        explicit = self.ns['build_pipeline'](C=3, character_weight=1).fit(
            self.ns['make_features'](train), train.category_id)
        np.testing.assert_allclose(model.predict_proba(self.ns['make_features'](test)),
                                   explicit.predict_proba(self.ns['make_features'](test)))
        self.ns['pd'].testing.assert_frame_equal(rows, original)

    def test_tuning_options_validate_and_clone_without_changing_defaults(self):
        for name in ['C', 'character_weight']:
            for value in [0, -1, True, float('inf'), float('nan')]:
                with self.subTest(name=name, value=value), self.assertRaises(ValueError):
                    self.ns['build_pipeline'](**{name: value})
        model = self.ns['clone'](self.ns['build_pipeline'](C=3, character_weight=0.5))
        self.assertEqual(model.named_steps['classifier'].C, 3)
        self.assertEqual(model.named_steps['features'].transformer_weights['characters'], 0.5)
        self.assertEqual(self.ns['build_pipeline']().named_steps['classifier'].C, 3)

    def test_text_comparison_matches_cohorts_and_counts_error_changes(self):
        rows, _, _, _ = self.load()
        rows = rows[rows.category_id.notna()]
        baseline = self.backtest(rows)
        candidate = self.backtest(rows)
        mask = (candidate.predictions.strategy == 'rolling') & (candidate.predictions.actual_category_id == 'gifts')
        candidate.predictions.loc[mask, 'predicted_category_id'] = 'gifts'
        comparison = compare_backtests({'baseline': baseline, 'candidate': candidate})
        self.assertEqual(comparison.summary.loc['candidate', 'corrected'], 1)
        self.assertEqual(comparison.summary.loc['candidate', 'introduced'], 0)
        self.assertEqual(comparison.summary.loc['candidate', 'mistakes_delta'], -1)
        self.assertEqual(set(comparison.changes.change), {'corrected'})
        self.assertEqual(len(comparison.category_metrics.query("variant == 'baseline'")),
                         len(comparison.category_metrics.query("variant == 'candidate'")))
        reverse = compare_backtests({'baseline': candidate, 'candidate': baseline})
        self.assertEqual(reverse.summary.loc['candidate', 'introduced'], 1)
        candidate.predictions.loc[mask, 'row_id'] = 999
        with self.assertRaisesRegex(ValueError, 'same rows'):
            compare_backtests({'baseline': baseline, 'candidate': candidate})
        with self.assertRaisesRegex(ValueError, 'baseline'):
            compare_backtests({'candidate': candidate})

    def test_blank_descriptions_and_unseen_accounts_work(self):
        rows, _, _, _ = self.load()
        rows['label'] = '!!!'
        labeled = rows[rows.category_id.notna()]
        model = self.ns['build_pipeline']().fit(self.ns['make_features'](labeled), labeled.category_id)
        unknown = rows.iloc[[-1]].copy()
        unknown['account_id'] = '__unknown_account__'
        unknown['amount_cents'] = -(2**63)
        scores = model.predict_proba(self.ns['make_features'](unknown))
        self.assertAlmostEqual(float(scores.sum()), 1.0)

    def test_top_three_handles_binary_and_test_only_classes(self):
        scores = np.array([[0.8, 0.2], [0.1, 0.9]])
        self.assertEqual(self.ns['top_k_accuracy'](['food', 'unseen'], scores, ['food', 'travel']), 0.5)

    def test_decay_weights_have_expected_ratio_and_normalization(self):
        rows, _, _, _ = self.load()
        rows = rows.iloc[:3].copy()
        rows['occurred_at'] = [date(2026, 1, 1), date(2026, 4, 1), date(2026, 6, 30)]
        weights = self.ns['time_decay_weights'](rows, 90)
        self.assertAlmostEqual(float(weights.mean()), 1)
        self.assertAlmostEqual(float(weights[1] / weights[0]), 2)
        self.assertAlmostEqual(float(weights[2] / weights[1]), 2)
        np.testing.assert_array_equal(weights, self.ns['time_decay_weights'](rows, 90))
        rows['occurred_at'] = date(2026, 1, 1)
        np.testing.assert_array_equal(self.ns['time_decay_weights'](rows, 90), np.ones(3))
        for invalid in [0, -1, float('nan'), float('inf'), True]:
            with self.subTest(invalid=invalid), self.assertRaisesRegex(ValueError, 'finite positive'):
                self.ns['time_decay_weights'](rows, invalid)
        with self.assertRaisesRegex(ValueError, 'at least one'):
            self.ns['time_decay_weights'](rows.iloc[:0], 90)

    def test_weighted_classifier_can_prefer_recent_labels(self):
        rows, _, _, _ = self.load()
        # Hold every input feature fixed to isolate the effect of sample weights.
        rows = self.ns['pd'].concat([rows.iloc[[0]]] * 23, ignore_index=True)
        rows['category_id'] = ['food'] * 20 + ['travel'] * 3
        rows['occurred_at'] = [date(2026, 1, 1)] * 20 + [date(2026, 4, 1)] * 3
        features = self.ns['make_features'](rows)
        features[self.ns['NUMERIC_FEATURES']] = 0.0
        plain = self.ns['build_pipeline']().fit(features, rows.category_id)
        weighted = self.ns['build_pipeline']().fit(
            features, rows.category_id,
            classifier__sample_weight=self.ns['time_decay_weights'](rows, 10),
        )
        self.assertEqual(plain.predict(features.iloc[:1])[0], 'food')
        self.assertEqual(weighted.predict(features.iloc[:1])[0], 'travel')

    def test_empty_and_one_category_exports_fail_at_load_cell(self):
        notebook = nbformat.read(NOTEBOOK, as_version=4)
        load_cell = next(cell.source for cell in notebook.cells if 'load' in cell.metadata.get('tags', []))
        for transactions, message in [([], 'No valid categorized'),
                                      ([synthetic_export()['transactions'][0]], 'at least two categories')]:
            payload = synthetic_export()
            payload['transactions'] = transactions
            self.load(payload)
            namespace = dict(self.ns, EXPORT_PATH=self.path, display=lambda *_: None)
            with self.subTest(message=message), self.assertRaisesRegex(ValueError, message):
                exec(load_cell, namespace)

    def backtest(self, rows, **kwargs):
        return run_backtest(
            rows, model_factory=self.ns['build_pipeline'], make_features=self.ns['make_features'],
            time_decay_weights=self.ns['time_decay_weights'], min_train_days=2,
            retrain_every_days=2, **kwargs,
        )

    def test_backtest_boundaries_pooled_metrics_and_identical_cohorts(self):
        rows, _, _, _ = self.load()
        rows = rows[rows.category_id.notna()]
        result = self.backtest(rows, start_date='2026-01-03', end_date='2026-01-11')
        rolling = result.predictions.query("strategy == 'rolling'")
        frozen = result.predictions.query("strategy == 'frozen'")
        self.assertEqual(len(rolling), 17)
        self.assertEqual(rolling.row_id.tolist(), frozen.row_id.tolist())
        self.assertFalse(rolling.row_id.duplicated().any())
        self.assertTrue((result.predictions.trained_through < result.predictions.occurred_at).all())
        self.assertEqual(frozen.trained_through.nunique(), 1)
        self.assertEqual(rolling.trained_through.nunique(), 4)
        self.assertEqual(result.summary.loc['rolling', 'unseen_category_transactions'], 1)
        self.assertAlmostEqual(result.summary.loc['rolling', 'accuracy'],
                               float((rolling.actual_category_id == rolling.predicted_category_id).mean()))
        self.assertEqual(int(result.confusion['rolling'].to_numpy().sum()), len(rolling))
        self.assertEqual(result.category_metrics.query("strategy == 'rolling'").support.sum(), len(rolling))

    def test_backtest_refits_preprocessing_and_learns_new_categories_later(self):
        payload = synthetic_export()
        payload['transactions'].append(dict(payload['transactions'][-2], id='later-gift', occurred_at='2026-01-12'))
        rows, _, _, _ = self.load(payload)
        rows = rows[rows.category_id.notna()]
        fits = []
        def factory():
            model = self.ns['build_pipeline']()
            fits.append(model)
            return model
        result = run_backtest(rows, model_factory=factory, make_features=self.ns['make_features'],
                              time_decay_weights=self.ns['time_decay_weights'], min_train_days=2,
                              retrain_every_days=1, start_date='2026-01-10')
        first_vocab = fits[0].named_steps['features'].named_transformers_['text'].vocabulary_
        self.assertNotIn('holdoutonlytoken', first_vocab)
        self.assertNotIn('gifts', fits[0].classes_)
        self.assertIn('gifts', fits[-1].classes_)
        later = result.predictions.query("transaction_id == 'later-gift'").set_index('strategy')
        self.assertFalse(later.loc['rolling', 'unseen_category'])
        self.assertTrue(later.loc['frozen', 'unseen_category'])
        self.assertIn('empty_test', set(result.windows.status))

    def test_backtest_partial_windows_skips_and_validation(self):
        rows, _, _, _ = self.load()
        rows = rows[rows.category_id.notna()].copy()
        result = self.backtest(rows, end_date='2026-01-06')
        self.assertEqual(result.windows.test_end_exclusive.max(), date(2026, 1, 6))
        self.assertEqual(result.predictions.occurred_at.max(), date(2026, 1, 5))
        rows.loc[rows.occurred_at < date(2026, 1, 5), 'category_id'] = 'food'
        result = self.backtest(rows)
        self.assertIn('insufficient_training_categories', set(result.windows.status))
        self.assertEqual(result.predictions.test_start.min(), date(2026, 1, 7))
        for options in [{'evaluation_days': 0}, {'evaluation_days': True},
                        {'start_date': '2026-01-01'}, {'end_date': '2026-01-02'}]:
            with self.subTest(options=options), self.assertRaises(ValueError):
                self.backtest(rows, **options)
        with self.assertRaisesRegex(ValueError, 'categorized'):
            self.backtest(rows.iloc[:0])
        rows['category_id'] = 'food'
        with self.assertRaisesRegex(ValueError, 'No windows'):
            self.backtest(rows)

    def test_description_novelty_uses_training_only_and_frozen_history(self):
        payload = synthetic_export()
        for transaction in payload['transactions']:
            if transaction['id'] in ['3-food', '4-food', '5-food']:
                transaction['label'] = 'New merchant'
            if transaction['id'] == '6-food':
                transaction['label'] = 'GROCERY---MARKET'
        rows, _, _, _ = self.load(payload)
        result = self.backtest(rows.loc[rows.category_id.notna()])
        rolling = result.predictions.query("strategy == 'rolling'").set_index('transaction_id')
        frozen = result.predictions.query("strategy == 'frozen'").set_index('transaction_id')
        self.assertTrue(rolling.loc['3-food', 'unseen_description'])
        self.assertTrue(rolling.loc['4-food', 'unseen_description'])
        self.assertFalse(rolling.loc['5-food', 'unseen_description'])
        self.assertTrue(frozen.loc['5-food', 'unseen_description'])
        self.assertFalse(rolling.loc['6-food', 'unseen_description'])
        self.assertTrue(rolling.loc['rare', 'unseen_category'])
        self.assertTrue(rolling.loc['rare', 'unseen_description'])
        cohort = result.cohorts.query("strategy == 'rolling'").set_index('cohort')
        self.assertEqual(cohort.loc['unseen_description', 'transactions'], 3)
        self.assertEqual(cohort.loc['unseen_description_known_category', 'transactions'], 2)
        self.assertEqual(cohort.loc['seen_description', 'transactions'] +
                         cohort.loc['unseen_description', 'transactions'], len(rolling))
        self.assertEqual(description_key(' ＣＡＦÉ---7Eleven '), 'café 7eleven')
        self.assertEqual(description_key('Cafe\u0301  123'), 'café 123')
        self.assertNotEqual(description_key('Store 123'), description_key('Store 456'))
        self.assertEqual(description_key('!!!'), '')

    def test_empty_unseen_cohorts_and_matching_comparison_flags(self):
        rows, _, _, _ = self.load()
        rows = rows[rows.category_id.notna()].copy()
        rows['label'] = 'same description'
        result = self.backtest(rows)
        comparison = compare_backtests({'baseline': result, 'candidate': result})
        unseen = comparison.cohorts.query("cohort == 'unseen_description'")
        self.assertTrue((unseen.transactions == 0).all())
        self.assertTrue(unseen.accuracy.isna().all())
        self.assertTrue((comparison.cohorts.query("cohort == 'all'").accuracy_delta == 0).all())
        candidate = self.backtest(rows)
        candidate.predictions.loc[candidate.predictions.strategy == 'rolling', 'unseen_description'] = True
        with self.assertRaisesRegex(ValueError, 'same rows'):
            compare_backtests({'baseline': result, 'candidate': candidate})

    def test_notebook_executes_end_to_end_without_changing_export(self):
        self.load()
        original = self.path.read_bytes()
        notebook = nbformat.read(NOTEBOOK, as_version=4)
        nbformat.validate(notebook)
        for cell in notebook.cells:
            if cell.cell_type == 'code':
                self.assertIsNone(cell.execution_count)
                self.assertEqual(cell.outputs, [])
            if 'configuration' in cell.metadata.get('tags', []):
                cell.source += f'\nEXPORT_PATH = Path({str(self.path)!r})\nBACKTEST_WARMUP_DAYS = 3\nBACKTEST_RETRAIN_DAYS = 2\n'
        assertions = '''
assert 'characters' in evaluation_model.named_steps['features'].named_transformers_
assert evaluation_model.named_steps['classifier'].C == 3.0
assert inference_model.named_steps['features'].transformer_weights == {'characters': 1.0}
assert set(backtest.summary.index) == {'rolling', 'frozen'}
assert 'unseen_description' in backtest.predictions
assert set(backtest.cohorts.cohort) == {'all', 'seen_description', 'unseen_description', 'unseen_description_known_category'}
assert len(backtest.predictions) > 0
assert (backtest.predictions.trained_through < backtest.predictions.occurred_at).all()
assert 'gifts' not in evaluation_model.classes_
assert 'gifts' in inference_model.classes_
assert DECAY_HALF_LIFE_DAYS == 150.0
assert set(metrics.index) == {'accuracy', 'macro_f1', 'top_3_accuracy'}
assert abs(train_weights.mean() - 1) < 1e-8
np.testing.assert_allclose(train_weights, time_decay_weights(train, 150))
assert 'holdoutonlytoken' not in evaluation_model.named_steps['features'].named_transformers_['text'].vocabulary_
assert len(uncategorized_predictions) == 1
try:
    predict_category('Reconciliation', 1000, '2026-02-01', 'savings')
except ValueError as exc:
    assert 'expenses accounts' in str(exc)
else:
    raise AssertionError('Net-worth account accepted')
for account in (None, 'checking', 'unseen'):
    result = predict_category('Grocery market', -1234, '2026-02-01', account)
    assert len(result) == 3
    assert set(result.category_id) == {'food', 'travel', 'gifts'}
    assert result.probability.is_monotonic_decreasing
    assert abs(result.probability.sum() - 1) < 1e-8
for invalid_amount in (True, 1.5, 2**63):
    try:
        predict_category('Test', invalid_amount, '2026-02-01')
    except ValueError:
        pass
    else:
        raise AssertionError('Invalid amount accepted')
'''
        notebook.cells.append(nbformat.v4.new_code_cell(assertions))
        # Kernel state and rendered outputs are temporary; never write the executed notebook.
        NotebookClient(notebook, timeout=120, kernel_name='python3',
                       resources={'metadata': {'path': str(ROOT)}}).execute()
        self.assertEqual(self.path.read_bytes(), original)


if __name__ == '__main__':
    unittest.main()
