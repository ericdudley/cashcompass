# CashCompass

CashCompass is a modular personal hub (including Personal Finance and Tasks/Scratchpad modules) built in Rust with Axum, Maud, HTMX, and SQLite.

## Stack

- **Backend**: Rust, Axum, Maud, SQLite (`rusqlite` + `r2d2`)
- **Frontend**: HTMX, Tailwind CSS + DaisyUI, server-rendered Maud components
- **Tests**: Rust integration tests (`tests/`) and Playwright E2E (`e2e-tests/`)

## Development

Run the app locally with dev routes enabled:

```bash
make dev
```

Or build and run the release binary:

```bash
make build
./target/release/cashcompass
```

The app runs at `http://localhost:8080`.

The **Budget** page (`/finance/budget?month=YYYY-MM`) groups monthly budgets separately from annual budgets. Each compact card shows a remaining balance, a combined progress bar, an expandable breakdown, and an **Edit budget** action. Monthly bars show spending, the current allowance left, and rollover reserves left; monthly funds are consumed before rollover. Overspending uses the original scale with an explicit excess amount. Refunds reduce net spending; net credits and non-positive allowances have explicit monetary states.

Choose **Monthly** or **Annual** per category, including Uncategorized. Type changes apply to the whole selected year and inherit until the next saved plan. Annual budgets use an explicit full-year amount, include spending already recorded in that year, and inherit into later years; edits are not prorated. Converting to monthly requires an amount starting in January of the selected year and preserves later scheduled contribution changes. Monthly contribution changes otherwise apply from their effective month until the next saved change. Unchanged values do not create changes.

New monthly budgets start with rollover off. Rollover changes are independent of contributions: enabling it starts with zero carry-in in the effective month; disabling discards incoming carry. When enabled, both unused funds and deficits carry within the calendar year, resetting in January. Existing budgets migrate with rollover on to preserve balances. Zero remains active; blank monthly amounts stop tracking from that month and clear the balance, while blank annual amounts stop tracking from the selected year onward.

The **Annual** view (`/finance/budget?view=annual&year=YYYY`) separates explicit annual budgets from annualized monthly budgets. Annualized amounts sum the year's scheduled contributions without adding rollover. Annual bars include a calendar-day pace marker, accounting for leap years; ahead of pace is informational, while exceeding the actual limit is an over-budget state.

Current progress uses transactions through local today; past periods use period-end, and future periods show plans without progress. Annual cards in monthly context use that month-end capped at today. Reporting cutoffs are labeled, and drilldowns use matching transaction dates across expense accounts. Historical corrections automatically update subsequent balances. Net worth accounts are excluded.

Backup version 5 preserves contribution changes, effective-year plans, and independent rollover changes. Versions 1–4 remain importable; legacy budgets import as monthly with rollover on. Backup restoration validates before replacing data and preserves Uncategorized and category UID mappings.

The **Transactions** page keeps its category breakdown collapsed by default, with compact totals always visible. Select “Show categories” (or focus the summary and press Enter/Space) to expand the details. The open/closed preference is retained for the browser tab, including after filtering or editing transactions.

The **Transactions** page shows a category breakdown for the active date, category, and search filters, including uncategorized activity. Net expenses subtract credits from spending; category shares use spending before credits.

Local environment variables can be stored in `.env`; copy `.env.example` to configure the app timezone.

## Local Category Suggestions

The transaction form uses an in-process pure-Rust word + character TF-IDF and L2-regularized multinomial logistic regression model. Suggestions require clicking **Use**; you can override them before saving. No API key or external inference service is required. Only expense-account transactions receive suggestions.

A fresh in-memory model trains in the background at startup and nightly at **03:00** in `CASHCOMPASS_TIMEZONE` (default `America/Los_Angeles`). The model uses categorized expense history, including archived accounts, with `C=3`, equal character weight, and a 150-day half-life time decay. Recommendations are empty until the first fit completes or when fewer than two categories have labeled history.

Nightly retraining serves the previous model until its replacement is ready. Failed or non-converged fits retain the previous model. Backup restoration and database resets discard the old model and rebuild; category names and IDs are resolved from current stable UIDs. Ordinary transaction/category corrections enter training at the next nightly fit or restart.

Models are never saved to disk and rebuild after each restart. Startup after 03:00 counts as that day's training attempt. The scheduler checks every 30 seconds and makes at most one nightly attempt per local date, including across daylight-saving transitions. Logs report readiness, eligible row/category counts, duration, and failure types without transaction descriptions. `/healthz` reports application liveness independently of model readiness.

## Testing

Run Rust unit/integration tests, clippy, and formatting checks:

```bash
make test
```

Run the full Playwright E2E suite:

```bash
make pw
```

Run everything:

```bash
make check
```

Useful targets:

```bash
make dev
make build
make test
make pw
make pw-ui
make docker
npm run test:e2e
```

## Environment Variables

| Variable | Default | Description |
|---|---|---|
| `CASHCOMPASS_DB_PATH` | `./data/cashcompass.db` | SQLite database path |
| `CASHCOMPASS_PORT` | `8080` | HTTP listen port |
| `CASHCOMPASS_DEV` | unset | Enables dev-only routes such as `/dev/reset` when `true` |
| `CASHCOMPASS_TIMEZONE` | `America/Los_Angeles` | Calendar timezone for monthly reports, transaction date presets, and nightly ML training |
| `RUST_LOG` | `info` | Tracing log level/filter |

## Docker

Build and run with Docker Compose:

```bash
docker compose up --build
```

Or build and run the image directly:

```bash
docker build -t ghcr.io/ericdudley/cashcompass:latest .
docker run --rm -p 8080:8080 -v cashcompass-data:/data ghcr.io/ericdudley/cashcompass:latest
```

The published image preserves the runtime contract:

- port `8080`
- database at `/data/cashcompass.db`
- persistent `/data` volume
- `/healthz` liveness endpoint

## Repository Layout

- `src/` contains the Rust application code (`platform/` and `modules/`)
- `static/` contains embedded CSS, JS, and favicon assets
- `tests/` contains Rust integration tests
- `e2e-tests/` contains Playwright specs, fixtures, and page objects
- `playwright.config.ts` is the Playwright configuration
