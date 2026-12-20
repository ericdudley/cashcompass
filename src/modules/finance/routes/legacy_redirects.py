from __future__ import annotations

from starlette.requests import Request
from starlette.responses import RedirectResponse

LEGACY_FINANCE_PAGES = (
    "/dashboard",
    "/flow",
    "/budget",
    "/income",
    "/accounts",
    "/accounts/reconcile",
    "/categories",
    "/transactions",
)


def register(rt):
    for legacy_path in LEGACY_FINANCE_PAGES:
        target_base = f"/finance{legacy_path}"

        def _make_redirect(dest: str):
            def _redirect(req: Request):
                qs = req.url.query
                location = f"{dest}?{qs}" if qs else dest
                return RedirectResponse(location, status_code=302)

            return _redirect

        rt(legacy_path, methods=["GET"])(_make_redirect(target_base))
