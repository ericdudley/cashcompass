# CashCompass – Agent & Developer Guide

## Current State

This repo is a Python/FastHTML modular personal hub.

- Shared platform infrastructure lives under `src/platform/`.
- Self-contained product modules live under `src/modules/<module_id>/` (currently `finance` and `tasks`).
- End-to-end coverage lives in `e2e-tests/` and runs through `playwright.pyserver.config.ts`.
- Python unit tests live in `tests/python/`.

## Repo Layout

```text
cashcompass/
├── src/
│   ├── main.py                      # Thin app bootstrap, module registry, DB init
│   ├── platform/                    # Shared hub shell, DB, module contract, utils
│   │   ├── db.py                    # SQLite wrapper & module-namespaced migrations
│   │   ├── module.py                # Module, NavItem, ModuleContext, ModuleRegistry
│   │   ├── layout.py                # Shared navbar, module switcher, page_layout, crud_page_layout
│   │   ├── hub.py                   # Hub Home (/) launcher page & route
│   │   ├── settings.py              # Global Hub Settings (/settings) page & route
│   │   ├── dev.py                   # Dev-only /dev/reset delegating to module reset hooks
│   │   ├── feedback.py              # Shared form_error component
│   │   ├── dates.py                 # Shared local timezone & date helpers
│   │   └── ids.py                   # Stable UID generator
│   └── modules/
│       ├── finance/                 # Personal finance module (/finance/*)
│       │   ├── module.py            # Module definition, wiring, lifecycle & reset hooks
│       │   ├── models.py
│       │   ├── seed.py
│       │   ├── migrations/          # Legacy unprefixed SQL migrations (0001..0006)
│       │   ├── repository/
│       │   ├── services/
│       │   ├── routes/              # /finance/* routes + legacy GET redirects
│       │   ├── components/
│       │   ├── utils/format.py
│       │   └── static/              # Module-scoped CSS/JS mounted at /static/modules/finance
│       └── tasks/                   # Tasks + collapsible Scratchpad module (/tasks)
│           ├── module.py
│           ├── models.py
│           ├── recurrence.py
│           ├── migrations/          # Namespaced SQL migrations (tasks:0001-initial)
│           ├── repository.py
│           ├── service.py
│           ├── routes.py
│           ├── components.py
│           └── static/              # Module-scoped CSS/JS mounted at /static/modules/tasks
├── static/                          # Shared platform assets (app.css, forms.js, hub.js)
├── tests/python/                    # Python unittest suite
├── e2e-tests/                       # Playwright E2E tests and page objects
│   ├── fixtures.ts                  # Resets all modules through /dev/reset before each test
│   ├── pages/                       # Page-object models
│   └── *.spec.ts                    # Feature specs
├── playwright.pyserver.config.ts    # Playwright config for the Python/FastHTML app
├── Dockerfile
└── Makefile
```

## Module Architecture

Each module is a vertical slice under `src/modules/<module_id>/` following the layered flow internally:

```text
models -> repository -> service -> routes -> components
```

Modules register with `ModuleRegistry` via a `Module` descriptor (`src/platform/module.py`):

- **Routing**: Every module owns its URL prefix (e.g. `/finance/*`, `/tasks`). Hub Home lives at `/`.
- **Navigation isolation**: The navbar renders the `Cash Compass / [Active Module ▾]` breadcrumb switcher, only the active module's `nav_items`, and a compact Global Settings link (`/settings`).
- **Asset isolation**: Module static directories mount at `/static/modules/<module_id>/`. `page_layout` injects a module's `styles` and `scripts` only on pages belonging to that module.
- **Persistence**: Modules share one SQLite file (`CASHCOMPASS_DB_PATH`). New modules must prefix their table names (e.g. `scratchpad_*`) and set `migration_namespace="<module_id>"` so migration versions never collide in `schema_migrations`. Finance retains `migration_namespace=None` for backwards compatibility with existing databases.
- **Lifecycle & test reset**: Inside `register(ctx)`, modules wire their own repositories/services and register optional `ctx.on_startup(...)`, `ctx.on_shutdown(...)`, and `ctx.on_reset(...)` hooks. `POST /dev/reset` runs every registered module's reset hook.

## Entry Points & Env Vars

- Main app: `src/main.py`
- Default port: `8080`
- Default DB path: `./src/data/cashcompass.db`

| Variable | Default | Description |
|---|---|---|
| `CASHCOMPASS_DB_PATH` | `./src/data/cashcompass.db` | Shared SQLite database |
| `CASHCOMPASS_MIGRATIONS_PATH` | `src/modules/finance/migrations` | Optional override for Finance SQL migrations directory |
| `CASHCOMPASS_PORT` | `8080` | HTTP port |
| `CASHCOMPASS_DEV` | unset | Enables `/dev/reset` and other dev-only endpoints when `true` |

## Running the App

```bash
.venv/bin/python -m uvicorn src.main:app --port 8080 --no-access-log
```

Example with a throwaway DB:

```bash
CASHCOMPASS_DB_PATH=/tmp/cashcompass.db CASHCOMPASS_DEV=true .venv/bin/python -m uvicorn src.main:app --port 8080 --no-access-log
```

## Running Tests

Python unit tests:

```bash
.venv/bin/python -m unittest discover -s tests/python -v
```

Playwright E2E tests:

```bash
npx playwright test --config playwright.pyserver.config.ts
```

Run one spec:

```bash
npx playwright test --config playwright.pyserver.config.ts e2e-tests/tasks.spec.ts
```

Run one test in isolation:

```bash
npx playwright test --config playwright.pyserver.config.ts e2e-tests/categories.spec.ts --grep "create category" --project=desktop
```

## FastHTML Conventions

### Routes

- Always declare explicit methods for read-only routes, e.g. `@rt("/finance/categories", methods=["GET"])`.
- Never rely on the default decorator behavior for page or partial routes; `GET` routes without explicit `methods` can swallow `POST` HTMX submissions.
- Render full pages via `ctx.render_page(active_nav, *content)` so the active module's nav links and scoped CSS/JS assets are included automatically.

### Components

- `*_page(...)` returns the full page body content tuple
- `*_list(...)` returns an HTMX-swappable list container
- `*_card(...)` or `*_row(...)` returns a single display item
- `*_card_edit(...)` or `*_row_edit(...)` returns the inline edit state
- Shared shell/navigation lives in `src/platform/layout.py`

### HTMX

HTMX attributes use FastHTML keyword args (`hx_get`, `hx_post`, `hx_put`, `hx_delete`, `hx_target`, `hx_swap`, `hx_include`, `hx_vals`, `hx_confirm`).

## Adding a New Module

1. Create `src/modules/<module_id>/` with `migrations/`, `models.py`, `repository.py`, `service.py`, `routes.py`, `components.py`, optional `static/`, and `module.py`.
2. Prefix new SQLite tables with `<module_id>_` and set `migration_namespace="<module_id>"`.
3. Return a `Module(...)` descriptor from `create_<module_id>_module()` and add it to the registration tuple in `src/main.py`.
4. Register a `ctx.on_reset(...)` hook so `/dev/reset` cleanly resets the module for Playwright tests.
5. Add unit tests in `tests/python/` and E2E page object + spec in `e2e-tests/`.

## Data Integrity Notes (Finance)

- Renaming an account must sync `transactions.account_label`
- Renaming a category must sync `transactions.category_label`
- Deleting a category must clear `transactions.category_id` and `transactions.category_label`
- Finance Backup & Restore is scoped strictly to Finance tables and must not modify other modules' tables.
