# CashCompass – Agent & Developer Guide

## Current State

This repo is a Rust/Axum/Maud modular personal hub.

- Shared platform infrastructure lives under `src/platform/`.
- Self-contained product modules live under `src/modules/<module_id>/` (currently `finance` and `tasks`).
- Static assets live under `static/` and are embedded into the binary via `rust-embed`.
- Rust integration tests live in `tests/`.
- End-to-end coverage lives in `e2e-tests/` and runs through `playwright.config.ts`.

## Repo Layout

```text
cashcompass/
├── Cargo.toml
├── Cargo.lock
├── Dockerfile                       # Multi-stage Rust builder -> debian:bookworm-slim runtime
├── Makefile
├── playwright.config.ts             # Playwright E2E config targeting ./target/release/cashcompass
├── src/
│   ├── main.rs                      # Binary entrypoint, env config, graceful shutdown
│   ├── lib.rs                       # AppState, init_app, build_router, module wiring
│   ├── platform/                    # Shared hub shell, DB, module contract, utils
│   │   ├── assets.rs                # Embedded static asset & favicon handlers (rust-embed)
│   │   ├── dates.rs                 # Shared local timezone (jiff) & date helpers
│   │   ├── db.rs                    # r2d2 SQLite pool (WAL, FK ON) & namespaced migrations
│   │   ├── dev.rs                   # Dev-only POST /dev/reset delegating to module reset hooks
│   │   ├── error.rs                 # Shared AppError -> HTTP response mapping
│   │   ├── feedback.rs              # Shared form_error Maud component
│   │   ├── forms.rs                 # Raw form-urlencoded parsing helpers
│   │   ├── hub.rs                   # Hub Home (/) launcher page & route
│   │   ├── ids.rs                   # Stable UID generator
│   │   ├── layout.rs                # Shared navbar, module switcher, page_layout, crud_page_layout
│   │   ├── module.rs                # ModuleDescriptor, NavItem, ModuleRegistry
│   │   └── settings.rs              # Global Hub Settings (/settings) page & route
│   └── modules/
│       ├── finance/                 # Personal finance module (/finance/*)
│       │   ├── mod.rs               # Module descriptor, init, reset, router
│       │   ├── models.rs
│       │   ├── format.rs
│       │   ├── seed.rs
│       │   ├── migrations/          # SQL migrations (0001..0006, embedded via include_str!)
│       │   ├── repository/
│       │   ├── services/            # Includes pure-Rust TF-IDF + L-BFGS category_model/
│       │   ├── routes/              # /finance/* routes + legacy GET redirects
│       │   └── components/          # Maud HTML components
│       └── tasks/                   # Tasks + collapsible Scratchpad module (/tasks)
│           ├── mod.rs
│           ├── models.rs
│           ├── recurrence.rs
│           ├── migrations/          # Namespaced SQL migrations (tasks:0001-initial)
│           ├── repository.rs
│           ├── service.rs
│           ├── routes.rs
│           └── components.rs
├── static/
│   ├── shared/                      # Shared assets (app.css, forms.js, hub.js, favicon.ico)
│   └── modules/                     # Module-scoped CSS/JS served at /static/modules/<module_id>/
├── tests/                           # Rust integration tests
└── e2e-tests/                       # Playwright E2E tests and page objects
    ├── fixtures.ts                  # Resets all modules through /dev/reset before each test
    ├── pages/                       # Page-object models
    └── *.spec.ts                    # Feature specs
```

## Module Architecture

Each module is a vertical slice under `src/modules/<module_id>/` following the layered flow internally:

```text
models -> repository -> service -> routes -> components
```

Modules register with `ModuleRegistry` via `ModuleDescriptor` (`src/platform/module.rs`):

- **Routing**: Every module owns its URL prefix (e.g. `/finance/*`, `/tasks`). Hub Home lives at `/`.
- **Navigation isolation**: The navbar renders the `Cash Compass / [Active Module ▾]` breadcrumb switcher, only the active module's `nav_items`, and a compact Global Settings link (`/settings`).
- **Asset isolation**: Module static directories live under `static/modules/<module_id>/` and are served at `/static/modules/<module_id>/`. `page_layout` injects a module's `styles` and `scripts` only on pages belonging to that module.
- **Persistence**: Modules share one SQLite file (`CASHCOMPASS_DB_PATH`) accessed via an `r2d2` connection pool (`WAL` mode, `foreign_keys = ON`, `busy_timeout = 5000ms`) offloaded through `Database::run` (`tokio::task::spawn_blocking`). New modules must prefix their table names (e.g. `tasks_*`) and pass `Some("<module_id>")` as the migration namespace so versions never collide in `schema_migrations`. Finance retains `None` for backwards compatibility with existing databases.
- **Lifecycle & test reset**: `init_app` initializes each module and registers reset hooks on `ModuleRegistry`. `POST /dev/reset` (enabled only when `CASHCOMPASS_DEV=true`) runs every registered module's reset hook.

## Entry Points & Env Vars

- Main binary: `src/main.rs` (`cashcompass`)
- Default port: `8080`
- Default DB path: `./data/cashcompass.db`

| Variable | Default | Description |
|---|---|---|
| `CASHCOMPASS_DB_PATH` | `./data/cashcompass.db` | Shared SQLite database |
| `CASHCOMPASS_PORT` | `8080` | HTTP port |
| `CASHCOMPASS_DEV` | unset | Enables `/dev/reset` and other dev-only endpoints when `true` |
| `CASHCOMPASS_TIMEZONE` | `America/Los_Angeles` | Local timezone for reports, date presets, and nightly ML training |
| `RUST_LOG` | `info` | Tracing log filter |

## Running the App

```bash
make dev
```

Or with a release binary and throwaway DB:

```bash
cargo build --release
CASHCOMPASS_DB_PATH=/tmp/cashcompass.db CASHCOMPASS_DEV=true ./target/release/cashcompass
```

## Running Tests

Rust tests, clippy, and formatting:

```bash
make test
```

Playwright E2E tests (builds release binary automatically):

```bash
make pw
```

Run both:

```bash
make check
```

Run one Playwright spec or single test:

```bash
npx playwright test e2e-tests/tasks.spec.ts
npx playwright test e2e-tests/categories.spec.ts --grep "create category" --project=desktop
```

## Axum & Maud Conventions

- Keep handlers thin: parse params/forms, run DB work inside `state.db.run(...)`, and return Maud `Markup` or Axum `Response`.
- Render full pages via `page_layout(...)` so the active module's nav links and scoped CSS/JS assets are included automatically.
- Component naming:
  - `*_page(...)` returns the full page body content
  - `*_list(...)` returns an HTMX-swappable list container
  - `*_card(...)` or `*_row(...)` returns a single display item
  - `*_card_edit(...)` or `*_row_edit(...)` returns the inline edit state
- HTMX attributes use standard HTML `hx-*` attributes inside Maud `html! { ... }` macros.

## Adding a New Module

1. Create `src/modules/<module_id>/` with `migrations/`, `models.rs`, `repository.rs`, `service.rs`, `routes.rs`, `components.rs`, and `mod.rs`, plus optional `static/modules/<module_id>/`.
2. Prefix new SQLite tables with `<module_id>_` and pass `Some("<module_id>")` to `db.run_migrations(...)`.
3. Wire `module_descriptor()`, `init(&db)`, `reset(&db)`, and `router()` in `src/lib.rs`.
4. Add Rust integration tests in `tests/` and Playwright page object + spec in `e2e-tests/`.

## Data Integrity Notes (Finance)

- Renaming an account must sync `transactions.account_label`
- Renaming a category must sync `transactions.category_label`
- Deleting a category must clear `transactions.category_id` and `transactions.category_label`
- Finance Backup & Restore is scoped strictly to Finance tables and must not modify other modules' tables.
