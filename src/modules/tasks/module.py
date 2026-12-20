from __future__ import annotations

from pathlib import Path

from src.modules.tasks.repository import TasksRepository
from src.modules.tasks.routes import register as register_routes
from src.modules.tasks.service import TasksService
from src.platform.db import Database
from src.platform.module import Module, ModuleContext

MODULE_DIR = Path(__file__).resolve().parent


def _seed_tasks(db: Database):
    TasksRepository(db).ensure_defaults()


def _register_tasks(ctx: ModuleContext):
    repo = TasksRepository(ctx.db)
    svc = TasksService(repo)
    ctx.on_reset(lambda target_db: TasksRepository(target_db).reset())
    register_routes(ctx.rt, svc, ctx.render_page)


def create_tasks_module() -> Module:
    return Module(
        id="tasks",
        name="Tasks",
        description="Task lists with due dates, recurring chores, and a collapsible scratchpad.",
        base_path="/tasks",
        entry_path="/tasks",
        nav_items=(),
        migrations_dir=MODULE_DIR / "migrations",
        migration_namespace="tasks",
        static_dir=MODULE_DIR / "static",
        styles=("tasks.css",),
        scripts=("tasks.js",),
        seed=_seed_tasks,
        register=_register_tasks,
    )
