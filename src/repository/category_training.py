"""Read a consistent training snapshot without sharing the request connection."""
from contextlib import closing
from pathlib import Path
import sqlite3


class CategoryTrainingRepository:
    def __init__(self, db_path: str):
        self.db_path = db_path

    def snapshot(self) -> list[dict]:
        uri = Path(self.db_path).resolve().as_uri() + '?mode=ro'
        with closing(sqlite3.connect(uri, uri=True, timeout=5)) as connection:
            connection.row_factory = sqlite3.Row
            return [dict(row) for row in connection.execute('''
                SELECT t.uid AS transaction_id,
                       COALESCE(NULLIF(t.iso8601, ''), REPLACE(t.yyyy_mm_dd, '_', '-')) AS occurred_at,
                       t.label, t.amount AS amount_cents,
                       a.uid AS account_id, a.account_type, c.uid AS category_id
                FROM transactions t
                JOIN accounts a ON a.id = t.account_id
                JOIN categories c ON c.id = t.category_id
                WHERE a.account_type = 'expenses'
                ORDER BY t.id
            ''').fetchall()]
