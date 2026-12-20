from __future__ import annotations
from typing import Optional
from src.platform.db import Database
from src.modules.finance.models import Transaction, TransactionFilter, MonthSum, AccountMonthBalance
from src.platform.ids import generate_uid

_COLS = """
    t.id,
    t.uid,
    t.iso8601,
    t.yyyy_mm_dd,
    t.amount,
    t.label,
    t.account_id,
    a.uid AS account_uid,
    t.account_label,
    t.category_id,
    c.uid AS category_uid,
    t.category_label,
    t.created_at,
    t.updated_at
"""


def _row_to_txn(row) -> Transaction:
    return Transaction(
        id=row["id"],
        uid=row["uid"] or "",
        iso8601=row["iso8601"] or "",
        date=row["yyyy_mm_dd"] or "",
        amount=row["amount"],
        label=row["label"] or "",
        account_id=row["account_id"],
        account_uid=row["account_uid"],
        account_label=row["account_label"] or "",
        category_id=row["category_id"],
        category_uid=row["category_uid"],
        category_label=row["category_label"] or "",
        created_at=row["created_at"] or "",
        updated_at=row["updated_at"] or "",
    )


class TransactionRepository:
    def __init__(self, db: Database):
        self.db = db

    def list(self, f: TransactionFilter) -> list[Transaction]:
        sql = f"""
            SELECT {_COLS}
            FROM transactions t
            LEFT JOIN accounts a ON t.account_id = a.id
            LEFT JOIN categories c ON t.category_id = c.id
            WHERE 1=1
        """
        args = []

        if f.date_from:
            sql += " AND t.yyyy_mm_dd >= ?"
            args.append(f.date_from)
        if f.date_to:
            sql += " AND t.yyyy_mm_dd <= ?"
            args.append(f.date_to)
        if f.label:
            sql += " AND t.label LIKE ?"
            args.append(f"%{f.label}%")
        if f.account_ids:
            placeholders = ",".join("?" * len(f.account_ids))
            sql += f" AND t.account_id IN ({placeholders})"
            args.extend(f.account_ids)
        if f.category_ids:
            category_ids = [cid for cid in f.category_ids if cid != 0]
            conditions = []
            if category_ids:
                placeholders = ",".join("?" * len(category_ids))
                conditions.append(f"t.category_id IN ({placeholders})")
                args.extend(category_ids)
            if 0 in f.category_ids:
                conditions.append("t.category_id IS NULL")
            sql += " AND (" + " OR ".join(conditions) + ")"
        if f.account_type:
            sql += " AND t.account_id IN (SELECT id FROM accounts WHERE account_type = ?)"
            args.append(f.account_type)

        sql += " ORDER BY t.yyyy_mm_dd DESC, t.id DESC"
        rows = self.db.execute(sql, args).fetchall()
        return [_row_to_txn(r) for r in rows]

    def list_all(self) -> list[Transaction]:
        rows = self.db.execute(
            f"""
            SELECT {_COLS}
            FROM transactions t
            LEFT JOIN accounts a ON t.account_id = a.id
            LEFT JOIN categories c ON t.category_id = c.id
            ORDER BY t.id ASC
            """
        ).fetchall()
        return [_row_to_txn(r) for r in rows]

    def get_by_id(self, id: int) -> Transaction:
        row = self.db.execute(
            f"""
            SELECT {_COLS}
            FROM transactions t
            LEFT JOIN accounts a ON t.account_id = a.id
            LEFT JOIN categories c ON t.category_id = c.id
            WHERE t.id = ?
            """,
            [id],
        ).fetchone()
        if row is None:
            raise ValueError(f"transaction {id} not found")
        return _row_to_txn(row)

    def create(self, iso8601: str, date: str, amount: int, label: str,
               account_id: Optional[int], account_label: str,
               category_id: Optional[int], category_label: str) -> Transaction:
        cur = self._insert(
            iso8601,
            date,
            amount,
            label,
            account_id,
            account_label,
            category_id,
            category_label,
        )
        self.db.commit()
        return self.get_by_id(cur.lastrowid)

    def create_many(self, records: list[tuple[str, str, int, str, Optional[int], str, Optional[int], str]]) -> int:
        if not records:
            return 0
        try:
            self.db.conn.execute("BEGIN")
            for record in records:
                self._insert(*record)
            self.db.commit()
        except Exception:
            self.db.conn.rollback()
            raise
        return len(records)

    def has_account_transactions(self, account_id: int) -> bool:
        return self.db.execute("SELECT 1 FROM transactions WHERE account_id = ? LIMIT 1", [account_id]).fetchone() is not None

    def update(self, id: int, iso8601: str, date: str, amount: int, label: str,
               account_id: int, account_label: str, category_id: Optional[int], category_label: str):
        self.db.execute(
            """UPDATE transactions SET iso8601 = ?, yyyy_mm_dd = ?, amount = ?, label = ?,
               account_id = ?, account_label = ?, category_id = ?, category_label = ?,
               updated_at = datetime('now') WHERE id = ?""",
            [iso8601, date, amount, label, account_id, account_label, category_id, category_label, id],
        )
        self.db.commit()

    def update_amount(self, id: int, amount: int):
        self.db.execute("UPDATE transactions SET amount = ?, updated_at = datetime('now') WHERE id = ?", [amount, id])
        self.db.commit()

    def update_label(self, id: int, label: str):
        self.db.execute("UPDATE transactions SET label = ?, updated_at = datetime('now') WHERE id = ?", [label, id])
        self.db.commit()

    def update_account(self, id: int, account_id: Optional[int], account_label: str):
        self.db.execute(
            "UPDATE transactions SET account_id = ?, account_label = ?, updated_at = datetime('now') WHERE id = ?",
            [account_id, account_label, id],
        )
        self.db.commit()

    def update_category(self, id: int, category_id: Optional[int], category_label: str):
        self.db.execute(
            "UPDATE transactions SET category_id = ?, category_label = ?, updated_at = datetime('now') WHERE id = ?",
            [category_id, category_label, id],
        )
        self.db.commit()

    def update_date(self, id: int, iso8601: str, date: str):
        self.db.execute(
            "UPDATE transactions SET iso8601 = ?, yyyy_mm_dd = ?, updated_at = datetime('now') WHERE id = ?",
            [iso8601, date, id],
        )
        self.db.commit()

    def delete(self, id: int):
        self.db.execute("DELETE FROM transactions WHERE id = ?", [id])
        self.db.commit()

    def sum_by_month(self, account_type: str, date_from: str = "", date_to: str = "") -> list[MonthSum]:
        sql = """
            SELECT replace(substr(t.yyyy_mm_dd, 1, 7), '_', '-') AS month, SUM(t.amount) AS total
            FROM transactions t
            JOIN accounts a ON t.account_id = a.id
            WHERE a.account_type = ?
        """
        args = [account_type]
        if date_from:
            sql += " AND t.yyyy_mm_dd >= ?"
            args.append(date_from)
        if date_to:
            sql += " AND t.yyyy_mm_dd <= ?"
            args.append(date_to)
        sql += " GROUP BY month ORDER BY month DESC"
        rows = self.db.execute(sql, args).fetchall()
        return [MonthSum(month=r["month"], amount=r["total"]) for r in rows]

    def balances_by_month(self, account_ids: list[int]) -> list[AccountMonthBalance]:
        if not account_ids:
            return []
        placeholders = ",".join("?" * len(account_ids))
        sql = f"""
            SELECT account_id, account_label, replace(substr(yyyy_mm_dd, 1, 7), '_', '-') AS month, SUM(amount) AS monthly_sum
            FROM transactions
            WHERE account_id IN ({placeholders})
            GROUP BY account_id, month
            ORDER BY account_id, month
        """
        rows = self.db.execute(sql, account_ids).fetchall()

        cumulative = {}
        result = []
        for r in rows:
            aid = r["account_id"]
            cumulative[aid] = cumulative.get(aid, 0) + r["monthly_sum"]
            result.append(AccountMonthBalance(
                account_id=aid,
                account_label=r["account_label"] or "",
                month=r["month"],
                balance=cumulative[aid],
            ))
        return result

    def balances_by_account(self, account_ids: list[int]) -> dict[int, int]:
        if not account_ids:
            return {}
        placeholders = ",".join("?" * len(account_ids))
        rows = self.db.execute(
            f"""
            SELECT account_id, COALESCE(SUM(amount), 0) AS balance
            FROM transactions
            WHERE account_id IN ({placeholders})
            GROUP BY account_id
            """,
            account_ids,
        ).fetchall()
        return {r["account_id"]: r["balance"] for r in rows}

    def sync_account_label(self, account_id: int, label: str):
        self.db.execute(
            "UPDATE transactions SET account_label = ?, updated_at = datetime('now') WHERE account_id = ?",
            [label, account_id],
        )
        self.db.commit()

    def sync_category_label(self, category_id: int, label: str):
        self.db.execute(
            "UPDATE transactions SET category_label = ?, updated_at = datetime('now') WHERE category_id = ?",
            [label, category_id],
        )
        self.db.commit()

    def clear_category(self, category_id: int):
        self.db.execute(
            "UPDATE transactions SET category_id = NULL, category_label = '', updated_at = datetime('now') WHERE category_id = ?",
            [category_id],
        )
        self.db.commit()

    def _insert(self, iso8601: str, date: str, amount: int, label: str,
                account_id: Optional[int], account_label: str,
                category_id: Optional[int], category_label: str):
        return self.db.execute(
            """
            INSERT INTO transactions (
                uid,
                iso8601,
                yyyy_mm_dd,
                amount,
                label,
                account_id,
                account_label,
                category_id,
                category_label
            ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)
            """,
            [generate_uid("txn"), iso8601, date, amount, label, account_id, account_label, category_id, category_label],
        )
