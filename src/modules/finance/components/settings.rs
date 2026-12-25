use maud::{html, Markup};

pub fn settings_page(imported_type: &str, error_msg: &str, dev_mode: bool, reset: bool) -> Markup {
    html! {
        header class="space-y-2" {
            h1 class="cc-page-title text-4xl font-semibold text-base-content" { "Settings" }
            p class="text-sm cc-muted" {
                "Finance data backup and exports. Looking for app theme? Manage it in "
                a href="/settings" class="link link-primary" { "Global Settings" }
                "."
            }
        }
        @if reset {
            div data-testid="settings-alert-success" class="alert alert-success shadow-sm" {
                "Database reset successfully."
            }
        }
        @if imported_type == "backup" {
            div data-testid="settings-alert-success" class="alert alert-success shadow-sm" {
                "Backup restored successfully."
            }
        }
        @if !error_msg.is_empty() {
            div data-testid="settings-alert-error" class="alert alert-error shadow-sm" {
                "Error: " (error_msg)
            }
        }
        section data-testid="settings-backup-section" class="cc-glass rounded-2xl p-6 space-y-4" {
            div class="space-y-1" {
                h2 class="text-lg font-semibold text-base-content" { "Backup & Restore" }
                p class="text-sm cc-muted" {
                    "Canonical CashCompass backup format for exact restore and long-term portability."
                }
            }
            div class="flex flex-col sm:flex-row gap-4" {
                form
                    id="settings-import-backup-form"
                    data-testid="settings-import-backup-form"
                    action="/finance/settings/import/backup"
                    method="POST"
                    enctype="multipart/form-data"
                    onsubmit="return confirm('This replaces the current database. Continue?')"
                    class="cc-glass flex-1 flex flex-col gap-3 rounded-xl p-4"
                {
                    p class="text-sm font-medium text-base-content" { "Restore from backup JSON" }
                    input
                        type="file"
                        name="file"
                        accept=".json,application/json"
                        required
                        id="settings-backup-file"
                        class="file-input file-input-bordered w-full";
                    button
                        type="submit"
                        id="settings-import-backup-submit"
                        class="btn btn-secondary self-start"
                    {
                        "Restore Backup"
                    }
                }
                div class="cc-glass flex-1 flex flex-col gap-3 rounded-xl p-4" {
                    p class="text-sm font-medium text-base-content" { "Export canonical backup" }
                    p class="text-xs cc-subtle" {
                        "Single JSON file with accounts, categories, transactions, and annual income using stable IDs."
                    }
                    a
                        href="/finance/settings/export/backup"
                        id="settings-export-backup-link"
                        class="btn btn-neutral btn-sm self-start"
                    {
                        "Export Backup"
                    }
                }
            }
        }
        section data-testid="settings-transactions-export-section" class="cc-glass rounded-2xl p-6 space-y-4" {
            div class="space-y-1" {
                h2 class="text-lg font-semibold text-base-content" { "Transactions CSV" }
                p class="text-sm cc-muted" {
                    "Flat ledger export for spreadsheets, pandas, and other tools outside CashCompass."
                }
            }
            div class="cc-glass flex flex-col gap-3 rounded-xl p-4" {
                p class="text-sm font-medium text-base-content" { "Export interoperability CSV" }
                p class="text-xs cc-subtle" {
                    "Columns: "
                    code { "transaction_id, date, amount_cents, amount, label, account, account_type, category, archived_account" }
                }
                a
                    href="/finance/settings/export/transactions.csv"
                    id="settings-export-transactions-link"
                    class="btn btn-neutral btn-sm self-start"
                {
                    "Export Transactions CSV"
                }
            }
        }
        @if dev_mode {
            section data-testid="settings-reset-section" class="rounded-2xl border border-error/30 bg-error/10 p-6 space-y-4" {
                div class="space-y-1" {
                    div class="flex items-center gap-2" {
                        h2 class="text-lg font-semibold text-error" { "Reset Database" }
                        span class="badge badge-error badge-outline" { "dev only" }
                    }
                    p class="text-sm cc-muted" {
                        "Deletes all annual income, transactions, categories, and accounts. Cannot be undone."
                    }
                }
                form
                    id="settings-reset-form"
                    data-testid="settings-reset-form"
                    action="/finance/settings/reset-database"
                    method="POST"
                    onsubmit="return confirm('This will permanently delete all data. Are you sure?')"
                {
                    button type="submit" id="settings-reset-submit" class="btn btn-error" {
                        "Reset Database"
                    }
                }
            }
        }
    }
}
