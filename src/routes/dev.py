from __future__ import annotations
from fasthtml.common import *
from src.db import Database, seed_if_empty


def register(rt, db: Database, dev_mode: bool, category_recommendation_svc=None):
    if not dev_mode:
        return

    @rt("/dev/reset", methods=["POST"])
    async def post():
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
        if category_recommendation_svc is not None:
            await category_recommendation_svc.rebuild()
        return "ok"
