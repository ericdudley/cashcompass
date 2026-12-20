# CashCompass

CashCompass is a modular personal hub (including Personal Finance and Scratchpad modules) built on the Python/FastHTML app in `src/`.

## Primary Stack

- **Backend**: Python, FastHTML, SQLite
- **Frontend**: HTMX, Tailwind, FastHTML components
- **Tests**: Playwright E2E against the Python app

## Development

Run the primary Python app:

```bash
make dev
```

Equivalent direct command:

```bash
CASHCOMPASS_DEV=true .venv/bin/python -m uvicorn src.main:app --port 8080 --reload
```

The app runs at `http://localhost:8080`.

The **Budget** page (`/budget?month=YYYY-MM`) groups monthly budgets separately from annual budgets. Each compact card shows a remaining balance, a combined progress bar, an expandable breakdown, and an **Edit budget** action. Monthly bars show spending, the current allowance left, and rollover reserves left; monthly funds are consumed before rollover. Overspending uses the original scale with an explicit excess amount. Refunds reduce net spending; net credits and non-positive allowances have explicit monetary states.

Choose **Monthly** or **Annual** per category, including Uncategorized. Type changes apply to the whole selected year and inherit until the next saved plan. Annual budgets use an explicit full-year amount, include spending already recorded in that year, and inherit into later years; edits are not prorated. Converting to monthly requires an amount starting in January of the selected year and preserves later scheduled contribution changes. Monthly contribution changes otherwise apply from their effective month until the next saved change. Unchanged values do not create changes.

New monthly budgets start with rollover off. Rollover changes are independent of contributions: enabling it starts with zero carry-in in the effective month; disabling discards incoming carry. When enabled, both unused funds and deficits carry within the calendar year, resetting in January. Existing budgets migrate with rollover on to preserve balances. Zero remains active; blank monthly amounts stop tracking from that month and clear the balance, while blank annual amounts stop tracking from the selected year onward.

The **Annual** view (`/budget?view=annual&year=YYYY`) separates explicit annual budgets from annualized monthly budgets. Annualized amounts sum the year's scheduled contributions without adding rollover. Annual bars include a calendar-day pace marker, accounting for leap years; ahead of pace is informational, while exceeding the actual limit is an over-budget state.

Current progress uses transactions through local today; past periods use period-end, and future periods show plans without progress. Annual cards in monthly context use that month-end capped at today. Reporting cutoffs are labeled, and drilldowns use matching transaction dates across expense accounts. Historical corrections automatically update subsequent balances. Net worth accounts are excluded.

Backup version 5 preserves contribution changes, effective-year plans, and independent rollover changes. Versions 1–4 remain importable; legacy budgets import as monthly with rollover on. Backup restoration validates before replacing data and preserves Uncategorized and category UID mappings.

The **Transactions** page keeps its category breakdown collapsed by default, with compact totals always visible. Select “Show categories” (or focus the summary and press Enter/Space) to expand the details. The open/closed preference is retained for the browser tab, including after filtering or editing transactions.

The **Transactions** page shows a category breakdown for the active date, category, and search filters, including uncategorized activity. Net expenses subtract credits from spending; category shares use spending before credits.

Local environment variables can be stored in `.env`; copy `.env.example` to configure the app timezone.

## Local category suggestions

The transaction form uses local word + character TF-IDF and logistic regression. Suggestions
require clicking **Use**; you can override them before saving. No API key or external inference
service is required. Only expense-account transactions receive suggestions.

A fresh in-memory model trains in the background at startup and nightly at **03:00** in
`CASHCOMPASS_TIMEZONE` (default `America/Los_Angeles`). The model uses categorized expense
history, including archived accounts, with the selected `C=3`, equal character weight, and
150-day time decay. Numerical computation is limited to four threads. Recommendations are
empty until the first fit completes or when fewer than two categories have labeled history.

Nightly retraining serves the previous model until its replacement is ready. Failed or
non-converged fits retain the previous model. Backup restoration and database resets discard
the old model and rebuild; category names and IDs are resolved from current stable UIDs.
Ordinary transaction/category corrections enter training at the next nightly fit or restart.

The scheduler belongs to the application process; the supported deployment uses one Uvicorn
worker. Models are never saved to disk and rebuild after each restart. Startup after 03:00
counts as that day's training attempt. The scheduler checks every 30 seconds and makes at
most one nightly attempt per local date, including across daylight-saving transitions.
Logs report readiness, eligible row/category counts, duration, and failure types without
transaction descriptions. `/healthz` continues to report application liveness independently
of model readiness.

## Local category prediction experiment

`notebooks/category_prediction.ipynb` trains and evaluates a local TF-IDF + logistic regression
category predictor from a version 5 JSON backup downloaded from Settings. It uses transaction
descriptions, amounts, accounts, and dates, with the newest approximately 20% held out for evaluation.
Only transactions linked to `expenses` accounts enter training, evaluation, and prediction previews;
net-worth and missing/unknown accounts are excluded. Manual predictions reject known non-expenses accounts.
Training uses exponential time decay with a 150-day half-life, giving recent samples more
importance. The same weighting applies to evaluation training, examples, and previews;
preprocessing and holdout metrics remain unweighted.

```bash
.venv/bin/python -m pip install -r requirements-notebooks.txt
.venv/bin/python -m jupyterlab notebooks/category_prediction.ipynb
```

Put your backup at `notebooks/local-data/backup.json` (ignored by Git), or edit `EXPORT_PATH`
in the notebook. Select the Python environment with these dependencies and run all cells.
Models stay in kernel memory; restart and rerun with a fresh export to retrain. The notebook
includes per-category metrics, mistakes, top-three predictions for editable inputs, and an
uncategorized transaction preview. The notebook is read-only and trains its own in-memory model;
the application independently trains from its database using the same shared model functions.
The reusable `notebooks/category_backtesting.py` harness also compares expanding-history
retraining with a frozen model on the same transactions. Configure the notebook's
`BACKTEST_*` settings: defaults evaluate the last 365 days after a 180-day warm-up,
retraining every 14 days; set `BACKTEST_RETRAIN_DAYS = 1` for nightly simulation.
Optional start/end dates select an explicit period (end exclusive). Each fit uses only
prior dates, including preprocessing. Results include pooled and per-window scores,
unseen-category counts, category reports, confusion matrices, and detailed mistakes.
Skipped/empty windows are recorded; a final partial window is included. Models stay in memory.
The selected model uses word unigrams/bigrams plus within-word character TF-IDF fragments of
length 3–5, without custom description normalization. Shared loading/model code lives in
`src/services/category_model.py`; export and evaluation helpers remain in
`notebooks/category_model.py`. Logistic regression defaults to `C=3`, character weight 1,
and a 150-day half-life for evaluation and inference.

The evaluation harness also reports seen versus previously unseen description cohorts
through `backtest.cohorts` and `comparison.cohorts`. Novelty is measured against each model's
training history using a case-folded Unicode-normalized key with punctuation/spacing ignored
and numbers retained. This is a description proxy, not a verified merchant identity. Repeats
within a window remain unseen until retraining; the frozen model retains its original history.
A separate unseen-with-known-category cohort excludes unlearnable new categories. Tables show
support, fraction, accuracy, macro F1, top-three accuracy, and mistakes. Compared models use
the same cohort rows and a common per-cohort category universe. Empty cohorts have zero support
and undefined scores. Overall evaluation rows/scores and model inputs stay unchanged.

The selected TF-IDF model was retained after comparisons with frozen and fine-tuned MiniLM.
On the same 1,078 rolling evaluation transactions, accuracy was 77.83% for TF-IDF,
76.99% for frozen MiniLM, and 77.09% for fine-tuned MiniLM. TF-IDF also led first-choice
accuracy on the 305 unseen descriptions (53.44%, 52.46%, and 52.79%, respectively).
The completed tuning and neural-model experiment notebooks and their optional dependencies
have been removed; the reusable backtesting and model-comparison APIs remain available.
Historical label edits/availability cannot be reconstructed from a current export, and this
period was used repeatedly during model selection, so these are retrospective exploratory
results. Clear notebook outputs before committing because they may contain personal data.

Validate the notebook and evaluation harness with:

```bash
.venv/bin/python -m unittest discover -s tests/notebooks -v
```

## Testing

Run the primary Python Playwright suite:

```bash
make pw
```

Useful targets:

```bash
make dev
make pw
make pw-ui
npm run test:e2e
```

## Environment Variables

| Variable | Default | Description |
|---|---|---|
| `CASHCOMPASS_DB_PATH` | `./src/data/cashcompass.db` | SQLite database path for the Python app |
| `CASHCOMPASS_MIGRATIONS_PATH` | `src/modules/finance/migrations` | Optional override for Finance SQL migrations path |
| `CASHCOMPASS_PORT` | `8080` | HTTP listen port |
| `CASHCOMPASS_DEV` | unset | Enables dev-only routes such as `/dev/reset` when `true` |
| `CASHCOMPASS_TIMEZONE` | `America/Los_Angeles` | Calendar timezone for monthly reports, transaction date presets, and demo data |

## Docker

Build and run the Python app with Docker Compose:

```bash
docker compose up --build
```

Or build the image directly:

```bash
docker build -t ghcr.io/ericdudley/cashcompass:latest .
docker run --rm -p 8080:8080 -v cashcompass-data:/data ghcr.io/ericdudley/cashcompass:latest
```

The published image preserves the existing runtime contract:

- port `8080`
- database at `/data/cashcompass.db`
- persistent `/data` volume

## Repository Layout

- `src/` contains the application code
- `static/` contains CSS and static assets
- `e2e-tests/` contains Playwright specs, fixtures, and page objects
- `playwright.pyserver.config.ts` is the only supported Playwright config
