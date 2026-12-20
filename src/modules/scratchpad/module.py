from __future__ import annotations

from pathlib import Path

from src.modules.scratchpad.repository import ScratchpadRepository
from src.modules.scratchpad.routes import register as register_routes
from src.modules.scratchpad.service import ScratchpadService
from src.platform.db import Database
from src.platform.module import Module, ModuleContext

MODULE_DIR = Path(__file__).resolve().parent


def _register_scratchpad(ctx: ModuleContext):
    repo = ScratchpadRepository(ctx.db)
    svc = ScratchpadService(repo)
    ctx.on_reset(lambda target_db: ScratchpadRepository(target_db).reset())
    register_routes(ctx.rt, svc, ctx.render_page)


def create_scratchpad_module() -> Module:
    return Module(
        id="scratchpad",
        name="Scratchpad",
        description="A single persistent note for quick thoughts, drafts, and snippets.",
        base_path="/scratchpad",
        entry_path="/scratchpad",
        nav_items=(),
        migrations_dir=MODULE_DIR / "migrations",
        migration_namespace="scratchpad",
        static_dir=MODULE_DIR / "static",
        scripts=("scratchpad.js",),
        register=_register_scratchpad,
    )
