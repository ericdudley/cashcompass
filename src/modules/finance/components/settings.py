from fasthtml.common import *


def settings_page(imported_type: str = "", imported_count: int = 0,
                  error_msg: str = "", dev_mode: bool = False, reset: bool = False):
    alerts = []

    if reset:
        alerts.append(
            Div("Database reset successfully.",
                data_testid="settings-alert-success",
                cls="alert alert-success shadow-sm")
        )

    if imported_type == "backup":
        alerts.append(
            Div("Backup restored successfully.",
                data_testid="settings-alert-success",
                cls="alert alert-success shadow-sm")
        )

    if error_msg:
        alerts.append(
            Div(f"Error: {error_msg}",
                data_testid="settings-alert-error",
                cls="alert alert-error shadow-sm")
        )

    backup_section = Section(
        Div(
            H2("Backup & Restore", cls="text-lg font-semibold text-base-content"),
            P("Canonical CashCompass backup format for exact restore and long-term portability.", cls="text-sm cc-muted"),
            cls="space-y-1",
        ),
        Div(
            Form(
                P("Restore from backup JSON", cls="text-sm font-medium text-base-content"),
                Input(type="file", name="file", accept=".json,application/json", required=True,
                      id="settings-backup-file",
                      cls="file-input file-input-bordered w-full"),
                Button("Restore Backup", type="submit",
                       id="settings-import-backup-submit",
                       cls="btn btn-secondary self-start"),
                id="settings-import-backup-form",
                data_testid="settings-import-backup-form",
                action="/finance/settings/import/backup",
                method="POST",
                enctype="multipart/form-data",
                onsubmit="return confirm('This replaces the current database. Continue?')",
                cls="cc-glass flex-1 flex flex-col gap-3 rounded-xl p-4",
            ),
            Div(
                P("Export canonical backup", cls="text-sm font-medium text-base-content"),
                P("Single JSON file with accounts, categories, transactions, and annual income using stable IDs.", cls="text-xs cc-subtle"),
                A("Export Backup", href="/finance/settings/export/backup",
                  id="settings-export-backup-link",
                  cls="btn btn-neutral btn-sm self-start"),
                cls="cc-glass flex-1 flex flex-col gap-3 rounded-xl p-4",
            ),
            cls="flex flex-col sm:flex-row gap-4",
        ),
        data_testid="settings-backup-section",
        cls="cc-glass rounded-2xl p-6 space-y-4",
    )

    transactions_section = Section(
        Div(
            H2("Transactions CSV", cls="text-lg font-semibold text-base-content"),
            P("Flat ledger export for spreadsheets, pandas, and other tools outside CashCompass.", cls="text-sm cc-muted"),
            cls="space-y-1",
        ),
        Div(
            P("Export interoperability CSV", cls="text-sm font-medium text-base-content"),
            P(
                "Columns: ",
                Code("transaction_id, date, amount_cents, amount, label, account, account_type, category, archived_account"),
                cls="text-xs cc-subtle",
            ),
            A("Export Transactions CSV", href="/finance/settings/export/transactions.csv",
              id="settings-export-transactions-link",
              cls="btn btn-neutral btn-sm self-start"),
            cls="cc-glass flex flex-col gap-3 rounded-xl p-4",
        ),
        data_testid="settings-transactions-export-section",
        cls="cc-glass rounded-2xl p-6 space-y-4",
    )

    sections = [
        Header(
            H1("Settings", cls="cc-page-title text-4xl font-semibold text-base-content"),
            P(
                "Finance data backup and exports. Looking for app theme? Manage it in ",
                A("Global Settings", href="/settings", cls="link link-primary"),
                ".",
                cls="text-sm cc-muted",
            ),
            cls="space-y-2",
        ),
        *alerts,
        backup_section,
        transactions_section,
    ]

    if dev_mode:
        sections.append(
            Section(
                Div(
                    Div(
                        H2("Reset Database", cls="text-lg font-semibold text-error"),
                        Span("dev only", cls="badge badge-error badge-outline"),
                        cls="flex items-center gap-2",
                    ),
                    P("Deletes all annual income, transactions, categories, and accounts. Cannot be undone.", cls="text-sm cc-muted"),
                    cls="space-y-1",
                ),
                Form(
                    Button("Reset Database", type="submit",
                           id="settings-reset-submit",
                           cls="btn btn-error"),
                    id="settings-reset-form",
                    data_testid="settings-reset-form",
                    action="/finance/settings/reset-database",
                    method="POST",
                    onsubmit="return confirm('This will permanently delete all data. Are you sure?')",
                ),
                data_testid="settings-reset-section",
                cls="rounded-2xl border border-error/30 bg-error/10 p-6 space-y-4",
            )
        )

    return tuple(sections)
