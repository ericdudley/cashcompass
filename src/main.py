import logging
import os

from dotenv import load_dotenv
from fasthtml.common import *
from starlette.staticfiles import StaticFiles

from src.modules.finance.module import create_finance_module
from src.modules.scratchpad.module import create_scratchpad_module
from src.platform.db import Database
from src.platform.dev import register_dev_routes
from src.platform.hub import register_hub_routes
from src.platform.layout import page_layout
from src.platform.module import ModuleContext, ModuleRegistry
from src.platform.settings import register_settings_routes

load_dotenv()

logging.basicConfig(level=logging.INFO)
logger = logging.getLogger("cashcompass")

DB_PATH = os.environ.get("CASHCOMPASS_DB_PATH", "./src/data/cashcompass.db")
PORT = int(os.environ.get("CASHCOMPASS_PORT", "8080"))
DEV_MODE = os.environ.get("CASHCOMPASS_DEV", "").lower() == "true"


def _static_url(filename: str) -> str:
    path = os.path.join("./static", filename)
    try:
        version = int(os.path.getmtime(path))
        return f"/static/{filename}?v={version}"
    except OSError:
        return f"/static/{filename}"


app, rt = fast_app(
    pico=False,
    htmx=False,
    hdrs=(
        Link(rel="stylesheet", href="https://cdn.jsdelivr.net/npm/daisyui@5", type="text/css"),
        Link(rel="stylesheet", href="https://cdn.jsdelivr.net/npm/daisyui@5/themes.css", type="text/css"),
        Script(
            """
            (() => {
              const theme = localStorage.getItem("cashcompass-theme") || "abyss";
              document.documentElement.setAttribute("data-theme", theme);
            })();
            """
        ),
        Script(src="https://cdn.jsdelivr.net/npm/@tailwindcss/browser@4"),
        Script(src="https://unpkg.com/htmx.org@2.0.7"),
        Script(src=_static_url("forms.js"), defer=True),
        Script(src=_static_url("hub.js"), defer=True),
        Link(rel="stylesheet", href=_static_url("app.css")),
    ),
)


def _prioritize_literal_route(path: str):
    routes = app.router.routes
    target_idx = next((i for i, route in enumerate(routes) if getattr(route, "path", None) == path), None)
    static_idx = next(
        (i for i, route in enumerate(routes) if getattr(route, "path", None) == "/{fname:path}.{ext:static}"),
        None,
    )
    if target_idx is None or static_idx is None or target_idx < static_idx:
        return
    routes.insert(static_idx, routes.pop(target_idx))


# Init shared SQLite DB
db = Database(DB_PATH)

# Register hub modules
registry = ModuleRegistry(hub_name="Cash Compass")
for module in (create_finance_module(), create_scratchpad_module()):
    registry.add(module)

# Mount module static directories before the shared /static mount and FastHTML's catch-all static route
for module in registry.modules:
    if module.static_dir is not None and module.static_dir.exists():
        mount_path = f"/static/modules/{module.id}"
        app.mount(mount_path, StaticFiles(directory=str(module.static_dir)), name=f"module-static-{module.id}")
        _prioritize_literal_route(mount_path)

app.mount("/static", StaticFiles(directory="./static"), name="static")
_prioritize_literal_route("/static")

# Run migrations, seed, and wire routes for each module
for module in registry.modules:
    if module.migrations_dir is not None:
        db.run_migrations(module.migrations_dir, namespace=module.migration_namespace)
    if module.seed is not None:
        module.seed(db)
    ctx = ModuleContext(
        app=app,
        rt=rt,
        db=db,
        dev_mode=DEV_MODE,
        registry=registry,
        module=module,
        prioritize_literal_route=_prioritize_literal_route,
        _page_renderer=page_layout,
    )
    module.register(ctx)

for hook in registry.startup_hooks:
    app.on_event("startup")(hook)
for hook in registry.shutdown_hooks:
    app.on_event("shutdown")(hook)

# Hub & platform routes
register_hub_routes(rt, registry)
register_settings_routes(rt, registry)
register_dev_routes(rt, db, registry, DEV_MODE)


@rt("/healthz", methods=["GET"])
def get_healthz():
    return "ok"


serve(port=PORT)
