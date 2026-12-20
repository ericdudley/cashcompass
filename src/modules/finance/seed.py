from __future__ import annotations

from datetime import date

from src.platform.dates import local_today
from src.platform.db import Database
from src.platform.ids import generate_uid


def seed_if_empty(db: Database) -> bool:
    count = db.execute("SELECT COUNT(1) FROM accounts").fetchone()[0]
    if count > 0:
        return False

    db.execute(
        "INSERT INTO accounts (uid, label, account_type) VALUES (?, 'Checking', 'net_worth')",
        [generate_uid("acct")],
    )
    db.execute(
        "INSERT INTO accounts (uid, label, account_type) VALUES (?, 'Savings', 'net_worth')",
        [generate_uid("acct")],
    )
    db.execute(
        "INSERT INTO accounts (uid, label, account_type) VALUES (?, 'Daily Expenses', 'expenses')",
        [generate_uid("acct")],
    )
    db.commit()

    db.execute("INSERT INTO categories (uid, label) VALUES (?, 'Groceries')", [generate_uid("cat")])
    db.execute("INSERT INTO categories (uid, label) VALUES (?, 'Utilities')", [generate_uid("cat")])
    db.execute("INSERT INTO categories (uid, label) VALUES (?, 'Transport')", [generate_uid("cat")])
    db.commit()

    daily_id = db.execute("SELECT id FROM accounts WHERE label = 'Daily Expenses'").fetchone()[0]
    groc_id = db.execute("SELECT id FROM categories WHERE label = 'Groceries'").fetchone()[0]
    util_id = db.execute("SELECT id FROM categories WHERE label = 'Utilities'").fetchone()[0]
    trans_id = db.execute("SELECT id FROM categories WHERE label = 'Transport'").fetchone()[0]

    now = local_today()
    year, month = now.year, now.month

    def d(day):
        dt = date(year, month, day)
        return dt.strftime("%Y-%m-%d"), dt.strftime("%Y_%m_%d")

    d1_iso, d1_ymd = d(1)
    d2_iso, d2_ymd = d(2)
    d3_iso, d3_ymd = d(3)

    db.execute(
        """
        INSERT INTO transactions (
            uid, iso8601, yyyy_mm_dd, amount, label, account_id, account_label, category_id, category_label
        ) VALUES (?, ?, ?, -5432, 'Weekly shop', ?, 'Daily Expenses', ?, 'Groceries')
        """,
        [generate_uid("txn"), d1_iso, d1_ymd, daily_id, groc_id],
    )
    db.execute(
        """
        INSERT INTO transactions (
            uid, iso8601, yyyy_mm_dd, amount, label, account_id, account_label, category_id, category_label
        ) VALUES (?, ?, ?, -9800, 'Electric bill', ?, 'Daily Expenses', ?, 'Utilities')
        """,
        [generate_uid("txn"), d2_iso, d2_ymd, daily_id, util_id],
    )
    db.execute(
        """
        INSERT INTO transactions (
            uid, iso8601, yyyy_mm_dd, amount, label, account_id, account_label, category_id, category_label
        ) VALUES (?, ?, ?, -3200, 'Bus pass', ?, 'Daily Expenses', ?, 'Transport')
        """,
        [generate_uid("txn"), d3_iso, d3_ymd, daily_id, trans_id],
    )
    db.commit()
    return True


def reset_finance_tables(db: Database):
    db.execute("DELETE FROM budget_plans")
    db.execute("DELETE FROM monthly_budget_rollover")
    db.execute("DELETE FROM monthly_budgets")
    db.execute("DELETE FROM annual_incomes")
    db.execute("DELETE FROM transactions")
    db.execute("DELETE FROM categories")
    db.execute("DELETE FROM accounts")
    db.execute("DELETE FROM sqlite_sequence WHERE name IN ('annual_incomes','transactions','categories','accounts')")
    db.commit()
    seed_if_empty(db)
