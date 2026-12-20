from __future__ import annotations
from fasthtml.common import *
from src.modules.finance.services.category import CategoryService
from src.modules.finance.components.categories import category_card, category_card_edit, categories_list, categories_page


def register(rt, cat_svc: CategoryService, render_page):

    @rt("/finance/categories", methods=["GET"])
    def get():
        return render_page("categories", *categories_page(cat_svc.list()))

    @rt("/finance/categories", methods=["POST"])
    async def post(req: Request):
        form = await req.form()
        label = form.get("label", "")
        try:
            cat_svc.create(label)
        except ValueError as exc:
            return Response(str(exc), status_code=400)
        return categories_list(cat_svc.list())

    @rt("/finance/categories/{id}/label", methods=["PUT"])
    async def put_label(req: Request, id: int):
        form = await req.form()
        label = form.get("label", "")
        try:
            cat_svc.update_label(id, label)
        except ValueError as exc:
            return Response(str(exc), status_code=400)
        return category_card(cat_svc.get_by_id(id))

    @rt("/finance/categories/{id}", methods=["DELETE"])
    def delete(id: int):
        cat_svc.delete(id)
        return ""

    @rt("/finance/partials/categories", methods=["GET"])
    def get_list():
        return categories_list(cat_svc.list())

    @rt("/finance/partials/categories/{id}", methods=["GET"])
    def get_card(id: int):
        return category_card(cat_svc.get_by_id(id))

    @rt("/finance/partials/categories/{id}/edit", methods=["GET"])
    def get_card_edit(id: int):
        return category_card_edit(cat_svc.get_by_id(id))
