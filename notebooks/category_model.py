"""Export loading and evaluation helpers for the shared application model."""
from pathlib import Path
import json
import sys
sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import numpy as np
import pandas as pd
from src.modules.finance.services.category_model import (
    calendar_date, NUMERIC_FEATURES, FEATURE_COLUMNS, make_features,
    build_pipeline, time_decay_weights,
)

def load_export(path):
    path = Path(path).expanduser()
    if not path.is_file():
        raise ValueError(f'Export not found: {path}. Set EXPORT_PATH to your Settings JSON backup.')
    try:
        payload = json.loads(path.read_text(encoding='utf-8'))
    except (ValueError, UnicodeError) as exc:
        raise ValueError('Export must be a valid UTF-8 JSON backup.') from exc
    if not isinstance(payload, dict) or payload.get('format') != 'cashcompass.backup' or payload.get('version') != 5:
        raise ValueError('Expected a version 5 cashcompass.backup JSON export. Download a fresh backup from Settings.')

    def lookup(key):
        records = payload.get(key)
        if not isinstance(records, list):
            raise ValueError(f'Export {key} must be a list.')
        result = {}
        for record in records:
            if not isinstance(record, dict) or not isinstance(record.get('id'), str) or not record['id'].strip():
                raise ValueError(f'Every {key} record needs a non-empty string ID.')
            if record['id'] in result:
                raise ValueError(f'Duplicate ID in {key}: {record["id"]}')
            if not isinstance(record.get('label'), str) or not record['label'].strip():
                raise ValueError(f'Every {key} record needs a label.')
            result[record['id']] = record
        return result

    accounts = lookup('accounts')
    category_records = lookup('categories')
    category_labels = {key: record['label'] for key, record in category_records.items()}
    transactions = payload.get('transactions')
    if not isinstance(transactions, list):
        raise ValueError('Export transactions must be a list.')
    counts = dict(total_records=len(transactions), invalid_record=0, invalid_date=0,
                  invalid_amount=0, invalid_description=0, unresolved_category=0,
                  missing_or_unknown_account=0, non_expenses_account=0, labeled=0, uncategorized=0)
    rows = []
    for transaction in transactions:
        if not isinstance(transaction, dict):
            counts['invalid_record'] += 1
            continue
        try:
            occurred_at = calendar_date(transaction.get('occurred_at'))
        except (ValueError, TypeError, OverflowError):
            counts['invalid_date'] += 1
            continue
        amount = transaction.get('amount_cents')
        if isinstance(amount, bool) or not isinstance(amount, int) or not -(2**63) <= amount < 2**63:
            counts['invalid_amount'] += 1
            continue
        description = transaction.get('label', '')
        if not isinstance(description, str):
            counts['invalid_description'] += 1
            continue
        category_id = transaction.get('category_id')
        if category_id is not None and (not isinstance(category_id, str) or category_id not in category_labels):
            counts['unresolved_category'] += 1
            continue
        account_id = transaction.get('account_id')
        account = accounts.get(account_id) if isinstance(account_id, str) else None
        if account is None:
            counts['missing_or_unknown_account'] += 1
            continue
        if account.get('account_type') != 'expenses':
            counts['non_expenses_account'] += 1
            continue
        rows.append(dict(transaction_id=transaction.get('id'), occurred_at=occurred_at,
                         label=description, amount_cents=amount,
                         account_id=account_id, account_type='expenses',
                         category_id=category_id))
        counts['labeled' if category_id is not None else 'uncategorized'] += 1
    columns = ['transaction_id', 'occurred_at', 'label', 'amount_cents', 'account_id', 'account_type', 'category_id']
    return pd.DataFrame(rows, columns=columns), category_labels, accounts, counts


def chronological_split(rows, test_fraction=0.20):
    if not 0 < test_fraction < 1:
        raise ValueError('TEST_FRACTION must be between zero and one.')
    ordered = rows.sort_values('occurred_at', kind='stable').reset_index(drop=True)
    day_counts = ordered.groupby('occurred_at', sort=True).size()
    if len(day_counts) < 2:
        raise ValueError('Future holdout requires at least two distinct dates. Export a longer transaction history.')
    # Choose the closest whole-date boundary to the requested training size.
    boundaries = day_counts.cumsum().iloc[:-1]
    cutoff = int(boundaries.loc[(boundaries - len(ordered) * (1 - test_fraction)).abs().idxmin()])
    train, test = ordered.iloc[:cutoff].copy(), ordered.iloc[cutoff:].copy()
    if train['category_id'].nunique() < 2:
        raise ValueError('The chronological training period needs at least two categories. Use more history or reduce TEST_FRACTION.')
    return train, test


def top_k_accuracy(y_true, probabilities, classes, k=3):
    top = np.argsort(-probabilities, axis=1, kind='stable')[:, :min(k, len(classes))]
    # Test-only classes correctly count as misses, even when there are fewer than k trained classes.
    return float(np.mean(np.any(np.asarray(classes)[top] == np.asarray(y_true)[:, None], axis=1)))



