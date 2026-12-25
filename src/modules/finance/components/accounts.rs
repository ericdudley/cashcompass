use maud::{html, Markup};

use crate::modules::finance::models::Account;
use crate::platform::feedback::form_error;
use crate::platform::layout::crud_page_layout;

pub fn account_card(acct: &Account) -> Markup {
    let (type_cls, toggle_label, toggle_type) = if acct.account_type == "net_worth" {
        ("badge badge-success badge-soft", "→ expenses", "expenses")
    } else {
        ("badge badge-warning badge-soft", "→ net_worth", "net_worth")
    };

    let archive_label = if acct.is_archived {
        "Unarchive"
    } else {
        "Archive"
    };
    let archive_title = if acct.is_archived {
        "Unarchive account"
    } else {
        "Archive account"
    };

    html! {
        div
            data-error-scope="true"
            id=(format!("account-{}", acct.id))
            data-label=(acct.label)
            data-testid="account-card"
            class="card cc-glass p-4 flex flex-col gap-3"
        {
            (form_error())
            div class="flex items-start justify-between gap-2" {
                div class="flex flex-col gap-1" {
                    p class="text-sm font-medium text-base-content" { (acct.label) }
                    span class=(type_cls) { (acct.account_type) }
                }
                button
                    type="button"
                    class="btn btn-ghost btn-sm"
                    title="Edit label"
                    hx-get=(format!("/finance/partials/accounts/{}/edit", acct.id))
                    hx-target=(format!("#account-{}", acct.id))
                    hx-swap="outerHTML"
                {
                    "✎"
                }
            }
            div class="flex items-center gap-2 flex-wrap" {
                button
                    type="button"
                    class="btn btn-ghost btn-xs"
                    hx-put=(format!("/finance/accounts/{}/type", acct.id))
                    hx-vals=(format!(r#"{{"account_type":"{toggle_type}"}}"#))
                    hx-target=(format!("#account-{}", acct.id))
                    hx-swap="outerHTML"
                {
                    (toggle_label)
                }
                button
                    type="button"
                    class="btn btn-ghost btn-xs"
                    title=(archive_title)
                    hx-put=(format!("/finance/accounts/{}/archive", acct.id))
                    hx-target="#account-list"
                    hx-swap="outerHTML"
                {
                    (archive_label)
                }
                button
                    type="button"
                    class="btn btn-ghost btn-xs text-error ml-auto"
                    hx-delete=(format!("/finance/accounts/{}", acct.id))
                    hx-target=(format!("#account-{}", acct.id))
                    hx-swap="outerHTML"
                    hx-confirm=(format!("Delete account '{}'? This cannot be undone.", acct.label))
                {
                    "Delete"
                }
            }
        }
    }
}

pub fn account_card_edit(acct: &Account) -> Markup {
    html! {
        div
            data-error-scope="true"
            id=(format!("account-{}", acct.id))
            data-label=(acct.label)
            data-testid="account-card"
            class="card cc-glass p-4 flex flex-col gap-3"
        {
            (form_error())
            input
                type="text"
                id=(format!("label-{}", acct.id))
                name="label"
                value=(acct.label)
                autofocus
                onkeydown="if(event.key==='Enter'){event.preventDefault();this.closest('[id^=account-]').querySelector('button[hx-put]').click()}"
                class="input input-bordered input-sm w-full";
            div class="flex gap-2" {
                button
                    type="button"
                    class="btn btn-primary btn-sm"
                    hx-put=(format!("/finance/accounts/{}/label", acct.id))
                    hx-include=(format!("#label-{}", acct.id))
                    hx-target=(format!("#account-{}", acct.id))
                    hx-swap="outerHTML"
                {
                    "Save"
                }
                button
                    type="button"
                    class="btn btn-ghost btn-sm"
                    hx-get=(format!("/finance/partials/accounts/{}", acct.id))
                    hx-target=(format!("#account-{}", acct.id))
                    hx-swap="outerHTML"
                {
                    "Cancel"
                }
            }
        }
    }
}

pub fn accounts_list(active: &[Account], archived: &[Account]) -> Markup {
    html! {
        div id="account-list" class="flex flex-col gap-8" {
            section data-testid="active-accounts" {
                h2 class="mb-3 text-lg font-semibold text-base-content" { "Active" }
                div class="grid gap-3 md:grid-cols-2" {
                    @if active.is_empty() {
                        div class="rounded-xl border border-dashed border-base-300 p-6 text-sm cc-muted" {
                            "No active accounts."
                        }
                    } @else {
                        @for a in active { (account_card(a)) }
                    }
                }
            }
            @if !archived.is_empty() {
                section data-testid="archived-accounts" {
                    h2 class="mb-3 text-lg font-semibold cc-muted" { "Archived" }
                    div class="grid gap-3 md:grid-cols-2" {
                        @for a in archived { (account_card(a)) }
                    }
                }
            }
        }
    }
}

fn account_form() -> Markup {
    html! {
        div class="cc-crud-panel" {
            h2 class="text-sm font-semibold text-base-content/80" { "Add Account" }
            form
                data-error-scope="true"
                data-reset-on-success="true"
                hx-post="/finance/accounts"
                hx-target="#account-list"
                hx-swap="outerHTML"
                class="cc-form-stack"
            {
                (form_error())
                div class="flex flex-col gap-1" {
                    label for="account-label" class="label-text" { "Label" }
                    input
                        id="account-label"
                        type="text"
                        name="label"
                        required
                        placeholder="e.g. Checking"
                        class="input input-bordered w-full";
                }
                div class="flex flex-col gap-1" {
                    label for="account-type" class="label-text" { "Type" }
                    select id="account-type" name="account_type" class="select select-bordered w-full" {
                        option value="net_worth" { "net_worth" }
                        option value="expenses" { "expenses" }
                    }
                }
                div class="cc-form-actions" {
                    button type="submit" class="btn btn-primary w-full sm:w-auto" { "Add account" }
                }
            }
        }
    }
}

pub fn accounts_page(active: &[Account], archived: &[Account]) -> Markup {
    let header = html! {
        header class="space-y-2" {
            div class="flex flex-col gap-3 sm:flex-row sm:items-center sm:justify-between" {
                h1 class="cc-page-title text-4xl font-semibold text-base-content" { "Accounts" }
                a
                    href="/finance/accounts/reconcile"
                    data-testid="accounts-reconcile-link"
                    class="btn btn-secondary btn-sm"
                {
                    "Reconcile net worth"
                }
            }
        }
    };
    crud_page_layout(header, account_form(), accounts_list(active, archived))
}
