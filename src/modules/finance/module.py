from __future__ import annotations

import logging
import os
from pathlib import Path

from starlette.responses import RedirectResponse

from src.modules.finance.repository.account import AccountRepository
from src.modules.finance.repository.annual_income import AnnualIncomeRepository
from src.modules.finance.repository.budget import BudgetRepository
from src.modules.finance.repository.category import CategoryRepository
from src.modules.finance.repository.category_training import CategoryTrainingRepository
from src.modules.finance.repository.transaction import TransactionRepository
from src.modules.finance.routes import (
    accounts as accounts_routes,
    budget as budget_routes,
    categories as categories_routes,
    dashboard as dashboard_routes,
    flow as flow_routes,
    income as income_routes,
    legacy_redirects as legacy_redirects_routes,
    reconciliation as reconciliation_routes,
    settings as settings_routes,
    transactions as transactions_routes,
)
from src.modules.finance.seed import reset_finance_tables, seed_if_empty
from src.modules.finance.services.account import AccountService
from src.modules.finance.services.annual_income import AnnualIncomeService
from src.modules.finance.services.backup import BackupService
from src.modules.finance.services.budget import BudgetService
from src.modules.finance.services.category import CategoryService
from src.modules.finance.services.category_recommendation import CategoryRecommendationService
from src.modules.finance.services.flow import FlowService
from src.modules.finance.services.reconciliation import ReconciliationService
from src.modules.finance.services.transaction import TransactionService
from src.platform.db import Database
from src.platform.module import Module, ModuleContext, NavItem

logger = logging.getLogger("cashcompass.finance")

MODULE_DIR = Path(__file__).resolve().parent


def _register_finance(ctx: ModuleContext):
    db = ctx.db
    rt = ctx.rt

    txn_repo = TransactionRepository(db)
    acct_repo = AccountRepository(db)
    cat_repo = CategoryRepository(db)
    income_repo = AnnualIncomeRepository(db)
    budget_repo = BudgetRepository(db)

    acct_svc = AccountService(acct_repo, txn_repo)
    cat_svc = CategoryService(cat_repo, txn_repo)
    txn_svc = TransactionService(txn_repo)
    income_svc = AnnualIncomeService(income_repo)
    flow_svc = FlowService(income_svc, txn_svc)
    budget_svc = BudgetService(txn_svc, cat_svc, budget_repo)
    backup_svc = BackupService(db, acct_repo, cat_repo, txn_repo, income_repo, budget_repo)
    reconciliation_svc = ReconciliationService(acct_repo, txn_repo, txn_svc)
    category_recommendation_svc = CategoryRecommendationService(
        CategoryTrainingRepository(db.path).snapshot
    )

    ctx.on_startup(category_recommendation_svc.start)
    ctx.on_shutdown(category_recommendation_svc.stop)

    async def _reset(target_db: Database):
        reset_finance_tables(target_db)
        await category_recommendation_svc.rebuild()

    ctx.on_reset(_reset)

    logger.info("Local category recommendations: train at startup and nightly at 03:00 local time")

    @rt("/finance", methods=["GET"])
    def get_finance_root():
        return RedirectResponse("/finance/dashboard", status_code=302)

    accounts_routes.register(rt, acct_svc, ctx.render_page)
    income_routes.register(rt, income_svc, ctx.render_page)
    flow_routes.register(rt, flow_svc, ctx.render_page, ctx.static_url("flow.js"))
    budget_routes.register(rt, budget_svc, ctx.render_page)
    reconciliation_routes.register(rt, reconciliation_svc, ctx.render_page)
    categories_routes.register(rt, cat_svc, ctx.render_page)
    transactions_routes.register(
        rt, txn_svc, acct_svc, cat_svc, category_recommendation_svc, ctx.render_page
    )
    dashboard_routes.register(rt, acct_svc, cat_svc, txn_svc, ctx.render_page)
    settings_routes.register(
        rt,
        acct_svc,
        cat_svc,
        txn_svc,
        income_svc,
        backup_svc,
        budget_svc,
        ctx.dev_mode,
        ctx.render_page,
        category_recommendation_svc,
    )
    legacy_redirects_routes.register(rt)
    ctx.prioritize_literal_route("/finance/settings/export/transactions.csv")


def create_finance_module() -> Module:
    migrations_override = os.environ.get("CASHCOMPASS_MIGRATIONS_PATH")
    migrations_dir = Path(migrations_override) if migrations_override else (MODULE_DIR / "migrations")

    return Module(
        id="finance",
        name="Finance",
        description="Track accounts, transactions, budgets, annual income, and cash flow.",
        base_path="/finance",
        entry_path="/finance/dashboard",
        nav_items=(
            NavItem("dashboard", "Dashboard", "/finance/dashboard"),
            NavItem("flow", "Flow", "/finance/flow"),
            NavItem("budget", "Budget", "/finance/budget"),
            NavItem("income", "Annual Income", "/finance/income"),
            NavItem("accounts", "Accounts", "/finance/accounts"),
            NavItem("categories", "Categories", "/finance/categories"),
            NavItem("transactions", "Transactions", "/finance/transactions"),
            NavItem("settings", "Settings", "/finance/settings"),
        ),
        migrations_dir=migrations_dir,
        migration_namespace=None,
        static_dir=MODULE_DIR / "static",
        styles=("finance.css",),
        scripts=("budget.js", "transaction-filters.js", "transaction-form.js"),
        register=_register_finance,
        seed=seed_if_empty,
    )
