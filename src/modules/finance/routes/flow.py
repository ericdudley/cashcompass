from __future__ import annotations

from fasthtml.common import *

from src.modules.finance.components.flow import flow_page
from src.modules.finance.services.flow import FlowService


def register(rt, flow_svc: FlowService, render_page, flow_script_url: str):
    @rt("/finance/flow", methods=["GET"])
    def get(req: Request):
        data = flow_svc.build(req.query_params.get("year", ""))
        return render_page("flow", *flow_page(data, flow_script_url=flow_script_url))
