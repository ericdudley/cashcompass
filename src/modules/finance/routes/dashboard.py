from __future__ import annotations

from fasthtml.common import *

from src.modules.finance.components.dashboard import dashboard_page
from src.modules.finance.services.account import AccountService
from src.modules.finance.services.category import CategoryService
from src.modules.finance.services.dashboard import DashboardMetricsService
from src.modules.finance.services.transaction import TransactionService


def register(rt, acct_svc: AccountService, cat_svc: CategoryService, txn_svc: TransactionService, render_page):
    dashboard_svc = DashboardMetricsService(txn_svc)

    @rt("/finance/dashboard", methods=["GET"])
    def get(req: Request):
        accounts = acct_svc.list()
        categories = cat_svc.list()
        data = dashboard_svc.build(req.query_params, accounts, categories)
        return render_page("dashboard", *dashboard_page(data))
