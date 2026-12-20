from __future__ import annotations

from src.platform.db import Database
from src.platform.module import ModuleRegistry


def register_dev_routes(rt, db: Database, registry: ModuleRegistry, dev_mode: bool):
    if not dev_mode:
        return

    @rt("/dev/reset", methods=["POST"])
    async def post_dev_reset():
        await registry.reset_all(db)
        return "ok"
