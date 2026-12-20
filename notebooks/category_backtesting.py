"""Local, expanding-history evaluation; never persists models or transaction data."""
from dataclasses import dataclass
from datetime import timedelta
from time import perf_counter
import unicodedata

import numpy as np
import pandas as pd
from sklearn.metrics import accuracy_score, classification_report, confusion_matrix, f1_score


@dataclass
class BacktestResult:
    summary: pd.DataFrame
    windows: pd.DataFrame
    predictions: pd.DataFrame
    category_metrics: pd.DataFrame
    confusion: dict

    @property
    def cohorts(self):
        return score_cohorts(self.predictions, group_column='strategy')

    @property
    def errors(self):
        return self.predictions.loc[
            self.predictions.actual_category_id != self.predictions.predicted_category_id
        ].sort_values('probability', ascending=False)


def _positive_integer(name, value):
    if isinstance(value, bool) or not isinstance(value, int) or value < 1:
        raise ValueError(f'{name} must be a positive integer.')


def _scores(predictions, labels):
    return dict(
        transactions=len(predictions),
        accuracy=accuracy_score(predictions.actual_category_id, predictions.predicted_category_id),
        macro_f1=f1_score(predictions.actual_category_id, predictions.predicted_category_id,
                          labels=labels, average='macro', zero_division=0),
        top_3_accuracy=float(predictions.top_3_correct.mean()),
        mistakes=int((predictions.actual_category_id != predictions.predicted_category_id).sum()),
        unseen_category_transactions=int(predictions.unseen_category.sum()),
    )


def description_key(text):
    """Evaluation-only novelty key; never changes model inputs or uses labels."""
    text = unicodedata.normalize('NFKC', text).casefold()
    return ' '.join(''.join(char if char.isalnum() else ' ' for char in text).split())


def score_cohorts(predictions, *, group_column):
    """Common per-cohort label universe across compared groups; empty cohorts are explicit."""
    cohort_masks = {
        'all': np.ones(len(predictions), dtype=bool),
        'seen_description': ~predictions.unseen_description.to_numpy(),
        'unseen_description': predictions.unseen_description.to_numpy(),
        'unseen_description_known_category': (predictions.unseen_description & ~predictions.unseen_category).to_numpy(),
    }
    records = []
    for cohort, mask in cohort_masks.items():
        cohort_rows = predictions.loc[mask]
        labels = sorted(set(cohort_rows.actual_category_id) | set(cohort_rows.predicted_category_id))
        for group in predictions[group_column].unique():
            subset = cohort_rows.loc[cohort_rows[group_column] == group]
            total = int((predictions[group_column] == group).sum())
            scores = _scores(subset, labels) if len(subset) else dict(
                transactions=0, accuracy=np.nan, macro_f1=np.nan, top_3_accuracy=np.nan,
                mistakes=0, unseen_category_transactions=0,
            )
            records.append({group_column: group, 'cohort': cohort, 'fraction': len(subset) / total,
                            **scores})
    return pd.DataFrame(records)


def run_backtest(rows, *, model_factory, make_features, time_decay_weights,
                 half_life_days=150.0, retrain_every_days=30, min_train_days=180,
                 evaluation_days=365, start_date=None, end_date=None):
    """Compare expanding-history retraining with one frozen model on identical rows.

    Date ranges are [start, end); end_date defaults to the day after the newest row.
    Only dates strictly before each scheduled fit are used, including for preprocessing.
    Set retrain_every_days=1 to simulate nightly fits before each transaction date.
    Empty windows and windows lacking two training categories are explicitly recorded.
    No future rows are used to choose a viable training boundary.
    """
    for name, value in [('retrain_every_days', retrain_every_days),
                        ('min_train_days', min_train_days), ('evaluation_days', evaluation_days)]:
        _positive_integer(name, value)
    if rows.empty or rows.category_id.isna().any():
        raise ValueError('Backtesting requires non-empty, categorized transactions.')
    ordered = rows.sort_values('occurred_at', kind='stable').reset_index(drop=True)
    earliest, latest = ordered.occurred_at.min(), ordered.occurred_at.max()
    end = pd.Timestamp(end_date).date() if end_date is not None else latest + timedelta(days=1)
    warmup_end = earliest + timedelta(days=min_train_days)
    start = (pd.Timestamp(start_date).date() if start_date is not None
             else max(warmup_end, end - timedelta(days=evaluation_days)))
    if start < warmup_end:
        raise ValueError('start_date must leave at least min_train_days of history.')
    if start >= end:
        raise ValueError('No evaluation period after warm-up. Reduce min_train_days or provide more history.')

    records, window_records = [], []
    frozen_model = None
    frozen_info = None
    frozen_descriptions = None

    def fit(training):
        started = perf_counter()
        model = model_factory()
        model.fit(make_features(training), training.category_id,
                  classifier__sample_weight=time_decay_weights(training, half_life_days))
        return model, dict(train_rows=len(training), train_start=training.occurred_at.min(),
                           train_end=training.occurred_at.max(), train_categories=training.category_id.nunique(),
                           fit_seconds=perf_counter() - started)

    boundary = start
    while boundary < end:
        stop = min(boundary + timedelta(days=retrain_every_days), end)
        training = ordered.loc[ordered.occurred_at < boundary]
        testing = ordered.loc[(ordered.occurred_at >= boundary) & (ordered.occurred_at < stop)]
        window = dict(test_start=boundary, test_end_exclusive=stop, test_rows=len(testing))
        if testing.empty or training.category_id.nunique() < 2:
            window_records.append(dict(window, strategy='all', status=(
                'empty_test' if testing.empty else 'insufficient_training_categories')))
            boundary = stop
            continue
        rolling_model, info = fit(training)
        training_descriptions = set(training.label.map(description_key))
        if frozen_model is None:
            frozen_model, frozen_info = rolling_model, dict(info)
            frozen_descriptions = training_descriptions
        features = make_features(testing)
        for strategy, model, train_info in [('rolling', rolling_model, info),
                                             ('frozen', frozen_model, frozen_info)]:
            probabilities = model.predict_proba(features)
            classes = np.asarray(model.classes_)
            top = np.argsort(-probabilities, axis=1, kind='stable')[:, :min(3, len(classes))]
            predicted = classes[top[:, 0]]
            batch = testing[['transaction_id', 'occurred_at', 'label', 'amount_cents']].copy()
            batch['row_id'] = testing.index
            batch['strategy'] = strategy
            batch['test_start'] = boundary
            batch['trained_through'] = train_info['train_end']
            batch['actual_category_id'] = testing.category_id.to_numpy()
            batch['predicted_category_id'] = predicted
            batch['probability'] = probabilities.max(axis=1)
            batch['top_3_category_ids'] = [tuple(values) for values in classes[top]]
            batch['top_3_correct'] = np.any(classes[top] == testing.category_id.to_numpy()[:, None], axis=1)
            batch['unseen_category'] = ~testing.category_id.isin(classes).to_numpy()
            known_descriptions = training_descriptions if strategy == 'rolling' else frozen_descriptions
            batch['unseen_description'] = ~testing.label.map(description_key).isin(known_descriptions).to_numpy()
            records.append(batch)
            labels = sorted(set(classes) | set(testing.category_id))
            window_records.append(dict(window, strategy=strategy, status='evaluated',
                                       **train_info, **_scores(batch, labels)))
        boundary = stop
    if not records:
        raise ValueError('No windows could be evaluated: need future rows and at least two prior training categories.')
    predictions = pd.concat(records, ignore_index=True)
    windows = pd.DataFrame(window_records)
    # Fixed label universe makes pooled metrics comparable between strategies.
    labels = sorted(set(predictions.actual_category_id) | set(predictions.predicted_category_id))
    summaries, reports, matrices = [], [], {}
    for strategy, batch in predictions.groupby('strategy', sort=False):
        summaries.append(dict(strategy=strategy, **_scores(batch, labels)))
        report = pd.DataFrame(classification_report(
            batch.actual_category_id, batch.predicted_category_id, labels=labels,
            output_dict=True, zero_division=0,
        )).T.loc[labels].rename_axis('category_id').reset_index()
        report.insert(0, 'strategy', strategy)
        reports.append(report)
        matrices[strategy] = pd.DataFrame(confusion_matrix(
            batch.actual_category_id, batch.predicted_category_id, labels=labels),
            index=pd.Index(labels, name='actual'), columns=pd.Index(labels, name='predicted'))
    return BacktestResult(pd.DataFrame(summaries).set_index('strategy'), windows,
                          predictions, pd.concat(reports, ignore_index=True), matrices)


@dataclass
class BacktestComparison:
    summary: pd.DataFrame
    windows: pd.DataFrame
    category_metrics: pd.DataFrame
    changes: pd.DataFrame
    cohorts: pd.DataFrame


def compare_backtests(results, baseline='baseline'):
    """Compare rolling predictions on an identical cohort with one label universe."""
    if baseline not in results:
        raise ValueError('The baseline must be present in results.')
    batches = {name: result.predictions.loc[result.predictions.strategy == 'rolling']
               .sort_values('row_id').reset_index(drop=True)
               for name, result in results.items()}
    reference = batches[baseline]
    cohort_columns = ['row_id', 'occurred_at', 'test_start', 'actual_category_id', 'unseen_description', 'unseen_category']
    for name, batch in batches.items():
        if batch.row_id.duplicated().any() or not batch[cohort_columns].equals(reference[cohort_columns]):
            raise ValueError(f'{name} does not evaluate the same rows and windows as the baseline.')
    labels = sorted(set().union(*(set(batch.actual_category_id) | set(batch.predicted_category_id)
                                 for batch in batches.values())))
    summaries, windows, reports, changes = [], [], [], []
    base_correct = reference.actual_category_id == reference.predicted_category_id
    for name, batch in batches.items():
        evaluated = results[name].windows.query("strategy == 'rolling' and status == 'evaluated'")
        correct = batch.actual_category_id == batch.predicted_category_id
        summaries.append(dict(variant=name, **_scores(batch, labels),
                              total_fit_seconds=float(evaluated.fit_seconds.sum()),
                              corrected=int((~base_correct & correct).sum()),
                              introduced=int((base_correct & ~correct).sum())))
        for start, group in batch.groupby('test_start', sort=True):
            windows.append(dict(variant=name, test_start=start, **_scores(group, labels)))
        report = pd.DataFrame(classification_report(
            batch.actual_category_id, batch.predicted_category_id, labels=labels,
            output_dict=True, zero_division=0,
        )).T.loc[labels].rename_axis('category_id').reset_index()
        report.insert(0, 'variant', name)
        reports.append(report)
        if name != baseline:
            changed = batch.loc[correct != base_correct].copy()
            changed.insert(0, 'variant', name)
            changed['baseline_category_id'] = reference.loc[changed.index, 'predicted_category_id']
            changed['change'] = np.where(correct.loc[changed.index], 'corrected', 'introduced')
            changes.append(changed)
    summary = pd.DataFrame(summaries).set_index('variant')
    for metric in ['accuracy', 'macro_f1', 'top_3_accuracy', 'mistakes']:
        summary[f'{metric}_delta'] = summary[metric] - summary.loc[baseline, metric]
    category_metrics = pd.concat(reports, ignore_index=True)
    base_f1 = category_metrics.loc[category_metrics.variant == baseline].set_index('category_id')['f1-score']
    category_metrics['f1_delta'] = category_metrics['f1-score'] - category_metrics.category_id.map(base_f1)
    cohort_predictions = pd.concat([batch.assign(variant=name) for name, batch in batches.items()], ignore_index=True)
    cohorts = score_cohorts(cohort_predictions, group_column='variant')
    for metric in ['accuracy', 'macro_f1', 'top_3_accuracy', 'mistakes']:
        baseline_scores = cohorts.loc[cohorts.variant == baseline].set_index('cohort')[metric]
        cohorts[f'{metric}_delta'] = cohorts[metric] - cohorts.cohort.map(baseline_scores)
    return BacktestComparison(summary, pd.DataFrame(windows), category_metrics,
                              pd.concat(changes, ignore_index=True) if changes else pd.DataFrame(), cohorts)
