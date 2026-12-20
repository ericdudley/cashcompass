"""Selected category model shared by the application and evaluation notebook."""
from datetime import date, datetime
import numpy as np
import pandas as pd
from sklearn.compose import ColumnTransformer
from sklearn.feature_extraction.text import TfidfVectorizer
from sklearn.linear_model import LogisticRegression
from sklearn.pipeline import Pipeline
from sklearn.preprocessing import OneHotEncoder, StandardScaler

def calendar_date(value):
    """Preserve the calendar date written in an export, including legacy timestamps."""
    if not isinstance(value, str) or not value.strip():
        raise ValueError('Expected a calendar date or ISO timestamp.')
    value = value.strip()
    try:
        return date.fromisoformat(value)
    except ValueError:
        return datetime.fromisoformat(value.replace('Z', '+00:00')).date()


NUMERIC_FEATURES = ['log_amount', 'direction', 'month_sin', 'month_cos', 'weekday_sin', 'weekday_cos']
FEATURE_COLUMNS = ['description', 'account_id', 'account_type', *NUMERIC_FEATURES]


def make_features(rows):
    features = pd.DataFrame(index=rows.index)
    features['description'] = rows['label'].fillna('').str.strip().map(
        lambda text: text if any(character.isalnum() for character in text) else 'missingdescription'
    )
    features['account_id'] = rows['account_id'].fillna('__unknown_account__').astype(str)
    features['account_type'] = rows['account_type'].fillna('__unknown_type__').astype(str)
    amounts = rows['amount_cents'].astype(float)
    features['log_amount'] = np.log1p(np.abs(amounts))
    features['direction'] = np.sign(amounts)
    months = rows['occurred_at'].map(lambda value: value.month - 1)
    weekdays = rows['occurred_at'].map(lambda value: value.weekday())
    features['month_sin'] = np.sin(2 * np.pi * months / 12)
    features['month_cos'] = np.cos(2 * np.pi * months / 12)
    features['weekday_sin'] = np.sin(2 * np.pi * weekdays / 7)
    features['weekday_cos'] = np.cos(2 * np.pi * weekdays / 7)
    return features[FEATURE_COLUMNS]


def build_pipeline(random_seed=42, *, C=3.0, character_weight=1.0):
    """Selected word + character model; tuning options never change defaults."""
    for name, value in [('C', C), ('character_weight', character_weight)]:
        if isinstance(value, bool) or not np.isfinite(value) or value <= 0:
            raise ValueError(f'{name} must be a finite positive number.')
    preprocess = ColumnTransformer([
        ('text', TfidfVectorizer(ngram_range=(1, 2), token_pattern=r'(?u)\b\w+\b'), 'description'),
        ('account', OneHotEncoder(handle_unknown='ignore'), ['account_id', 'account_type']),
        ('numeric', StandardScaler(), NUMERIC_FEATURES),
        ('characters', TfidfVectorizer(analyzer='char_wb', ngram_range=(3, 5),
                                     min_df=1, max_features=30_000), 'description'),
    ], transformer_weights={'characters': character_weight})
    return Pipeline([
        ('features', preprocess),
        ('classifier', LogisticRegression(C=C, max_iter=1000, random_state=random_seed)),
    ])


def time_decay_weights(rows, half_life_days=150.0):
    """Exponential recency weights relative to the newest row in this training set."""
    if isinstance(half_life_days, bool) or not np.isfinite(half_life_days) or half_life_days <= 0:
        raise ValueError('DECAY_HALF_LIFE_DAYS must be a finite positive number.')
    if rows.empty:
        raise ValueError('Time decay requires at least one training transaction.')
    newest = rows['occurred_at'].max()
    ages = rows['occurred_at'].map(lambda value: (newest - value).days).to_numpy(dtype=float)
    # Keep weights positive even for extreme histories or very short half-lives.
    weights = np.maximum(np.exp2(-ages / half_life_days), np.finfo(float).tiny)
    # Mean one preserves total sample weight, keeping regularization comparable.
    return weights / weights.mean()
