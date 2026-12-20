from __future__ import annotations
from fasthtml.common import *
from src.modules.finance.services.account import AccountService
from src.modules.finance.components.accounts import account_card, account_card_edit, accounts_list, accounts_page


def _split(accts):
    active = [a for a in accts if not a.is_archived]
    archived = [a for a in accts if a.is_archived]
    return active, archived


def register(rt, acct_svc: AccountService, render_page):

    @rt("/finance/accounts", methods=["GET"])
    def get(req: Request):
        active, archived = _split(acct_svc.list())
        return render_page("accounts", *accounts_page(active, archived))

    @rt("/finance/accounts", methods=["POST"])
    async def post(req: Request):
        form = await req.form()
        label = form.get("label", "")
        account_type = form.get("account_type", "net_worth")
        if account_type not in ("net_worth", "expenses"):
            account_type = "net_worth"
        try:
            acct_svc.create(label, account_type)
        except ValueError as exc:
            return Response(str(exc), status_code=400)
        active, archived = _split(acct_svc.list())
        return accounts_list(active, archived)

    @rt("/finance/accounts/{id}/label", methods=["PUT"])
    async def put_label(req: Request, id: int):
        form = await req.form()
        label = form.get("label", "")
        try:
            acct_svc.update_label(id, label)
        except ValueError as exc:
            return Response(str(exc), status_code=400)
        return account_card(acct_svc.get_by_id(id))

    @rt("/finance/accounts/{id}/type", methods=["PUT"])
    async def put_type(req: Request, id: int):
        form = await req.form()
        account_type = form.get("account_type", "net_worth")
        if account_type not in ("net_worth", "expenses"):
            account_type = "net_worth"
        acct_svc.update_type(id, account_type)
        return account_card(acct_svc.get_by_id(id))

    @rt("/finance/accounts/{id}/archive", methods=["PUT"])
    def put_archive(id: int):
        acct_svc.toggle_archived(id)
        active, archived = _split(acct_svc.list())
        return accounts_list(active, archived)

    @rt("/finance/accounts/{id}", methods=["DELETE"])
    def delete(id: int):
        try:
            acct_svc.delete(id)
        except ValueError as exc:
            return Response(str(exc), status_code=409)
        return ""

    @rt("/finance/partials/accounts", methods=["GET"])
    def get_list():
        active, archived = _split(acct_svc.list())
        return accounts_list(active, archived)

    @rt("/finance/partials/accounts/{id}", methods=["GET"])
    def get_card(id: int):
        return account_card(acct_svc.get_by_id(id))

    @rt("/finance/partials/accounts/{id}/edit", methods=["GET"])
    def get_card_edit(id: int):
        return account_card_edit(acct_svc.get_by_id(id))
