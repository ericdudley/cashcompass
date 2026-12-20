from __future__ import annotations

from fasthtml.common import *
from fasthtml.common import to_xml
from starlette.responses import RedirectResponse
from starlette.responses import Response as StarletteResponse

from src.modules.finance.components.reconciliation import reconciliation_page
from src.modules.finance.services.reconciliation import ReconciliationService
from src.platform.dates import local_today
from src.modules.finance.utils.format import parse_cents


def _parse_balance_cents(raw_value: str) -> int:
    normalized = (raw_value or "").strip().replace("$", "").replace(",", "")
    if not normalized:
        raise ValueError("latest balance is required")
    return parse_cents(normalized)


def _render_page(
    render_page,
    reconciliation_svc: ReconciliationService,
    latest_values: dict[int, str] | None = None,
    invalid_accounts: set[int] | None = None,
    success_count: int = 0,
    status_msg: str = "",
    error_msg: str = "",
):
    rows = reconciliation_svc.list_rows()
    return render_page(
        "accounts",
        *reconciliation_page(
            rows,
            latest_values=latest_values,
            invalid_accounts=invalid_accounts,
            success_count=success_count,
            status_msg=status_msg,
            error_msg=error_msg,
        ),
    )


def register(rt, reconciliation_svc: ReconciliationService, render_page):

    @rt("/finance/accounts/reconcile", methods=["GET"])
    def get(req: Request):
        saved_str = req.query_params.get("saved", "0")
        status = req.query_params.get("status", "")
        try:
            saved_count = int(saved_str)
        except (TypeError, ValueError):
            saved_count = 0

        status_msg = ""
        if status == "no_changes":
            status_msg = "No balance adjustments were needed."

        return _render_page(
            render_page,
            reconciliation_svc,
            success_count=saved_count,
            status_msg=status_msg,
        )

    @rt("/finance/accounts/reconcile", methods=["POST"])
    async def post(req: Request):
        form = await req.form()
        rows = reconciliation_svc.list_rows()
        latest_values = {}
        invalid_accounts = set()
        latest_balance_cents = {}

        for row in rows:
            field_name = f"latest_balance_{row.account.id}"
            raw_value = str(form.get(field_name, "") or "").strip()
            latest_values[row.account.id] = raw_value
            if not raw_value:
                latest_balance_cents[row.account.id] = None
                continue
            try:
                latest_balance_cents[row.account.id] = _parse_balance_cents(raw_value)
            except ValueError:
                invalid_accounts.add(row.account.id)

        if invalid_accounts:
            return StarletteResponse(
                to_xml(_render_page(
                    render_page,
                    reconciliation_svc,
                    latest_values=latest_values,
                    invalid_accounts=invalid_accounts,
                    error_msg="Enter valid balances for every non-blank row.",
                )),
                media_type="text/html",
                status_code=400,
            )

        try:
            saved_count = reconciliation_svc.create_adjustments(latest_balance_cents, local_today().isoformat())
        except ValueError as exc:
            return StarletteResponse(
                to_xml(_render_page(render_page, reconciliation_svc, latest_values=latest_values, error_msg=str(exc))),
                media_type="text/html", status_code=400,
            )

        if saved_count == 0:
            return RedirectResponse("/finance/accounts/reconcile?status=no_changes", status_code=303)
        return RedirectResponse(f"/finance/accounts/reconcile?saved={saved_count}", status_code=303)
