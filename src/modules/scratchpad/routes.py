from __future__ import annotations

from fasthtml.common import *
from starlette.responses import JSONResponse, RedirectResponse

from src.modules.scratchpad.components import scratchpad_page
from src.modules.scratchpad.service import ScratchpadService


def register(rt, svc: ScratchpadService, render_page):
    @rt("/scratchpad", methods=["GET"])
    def get():
        note = svc.get()
        return render_page("scratchpad", *scratchpad_page(note))

    @rt("/scratchpad", methods=["PUT"])
    async def put(req: Request):
        form = await req.form()
        content = form.get("content", "")
        if not isinstance(content, str):
            return Response("content must be a string", status_code=400)
        note = svc.save(content)
        return JSONResponse({"status": "saved", "updated_at": note.updated_at})

    @rt("/scratchpad", methods=["POST"])
    async def post(req: Request):
        form = await req.form()
        content = form.get("content", "")
        if not isinstance(content, str):
            return Response("content must be a string", status_code=400)
        svc.save(content)
        return RedirectResponse("/scratchpad", status_code=303)
