use std::collections::HashSet;

use maud::{html, Markup};

use crate::modules::finance::components::budget::category_breakdown_panel;
use crate::modules::finance::components::filter_controls::{checklist_filter, ChecklistItem};
use crate::modules::finance::format::{cents_display, cents_input};
use crate::modules::finance::models::{Account, Category, RecommendationResult, Transaction};
use crate::modules::finance::services::budget::category_breakdown;
use crate::platform::dates::{date_context_label, fmt_date, fmt_date_with_context};
use crate::platform::feedback::form_error;
use crate::platform::forms::encode_query_owned;
use crate::platform::layout::crud_page_layout;

const PRESETS: &[(&str, &str)] = &[
    ("this_month", "This Month"),
    ("last_month", "Last Month"),
    ("this_year", "This Year"),
    ("all_time", "All Time"),
];

const RECOMMEND_INCLUDE: &str = "#transaction-form input[name='date'], #transaction-form input[name='label'], #transaction-form input[name='amount'], #transaction-form select[name='amount_mode'], #transaction-form select[name='category_id'], #transaction-form select[name='account_id']";

pub struct TransactionGroup {
    pub date: String,
    pub transactions: Vec<Transaction>,
    pub subtotal: i64,
}

pub struct FilterState {
    pub account_type: String,
    pub date_preset: String,
    pub date_from: String,
    pub date_to: String,
    pub label: String,
    pub category_ids: Vec<i64>,
}

pub struct TransactionFormData {
    pub accounts: Vec<Account>,
    pub categories: Vec<Category>,
    pub today: String,
    pub last_account_id: i64,
    pub account_type: String,
    pub ai_enabled: bool,
}

pub fn transaction_row(txn: &Transaction) -> Markup {
    let amt_cls = if txn.amount < 0 {
        "w-20 sm:w-24 shrink-0 text-right font-mono font-medium text-error"
    } else {
        "w-20 sm:w-24 shrink-0 text-right font-mono font-medium text-success"
    };
    let acct_content = if txn.account_label.is_empty() {
        "—"
    } else {
        &txn.account_label
    };
    let cat_content = if txn.category_label.is_empty() {
        "—"
    } else {
        &txn.category_label
    };

    html! {
        div
            id=(format!("transaction-{}", txn.id))
            data-testid="transaction-row"
            class="flex items-center gap-2 sm:gap-4 px-4 py-3 text-sm group hover:bg-base-200/60"
        {
            span class=(amt_cls) { (cents_display(txn.amount)) }
            span class="flex-1 min-w-0 truncate text-base-content" {
                @if txn.label.is_empty() {
                    span class="cc-subtle" { "—" }
                } @else {
                    (txn.label)
                }
            }
            span class="hidden sm:block w-32 shrink-0 truncate cc-muted" { (acct_content) }
            span class="hidden sm:block w-28 shrink-0 truncate cc-muted" { (cat_content) }
            div class="flex gap-2 opacity-100 sm:opacity-0 sm:group-hover:opacity-100 transition-opacity" {
                button
                    type="button"
                    hx-get=(format!("/finance/partials/transactions/{}/edit", txn.id))
                    hx-target=(format!("#transaction-{}", txn.id))
                    hx-swap="outerHTML"
                    class="btn btn-ghost btn-xs"
                {
                    "Edit"
                }
                button
                    type="button"
                    hx-delete=(format!("/finance/transactions/{}", txn.id))
                    hx-target="#transaction-results"
                    hx-swap="outerHTML"
                    hx-confirm="Delete this transaction?"
                    class="btn btn-ghost btn-xs text-error"
                {
                    "Delete"
                }
            }
        }
    }
}

pub fn transaction_row_edit(
    txn: &Transaction,
    accounts: &[Account],
    categories: &[Category],
) -> Markup {
    let iso_date = if txn.iso8601.len() >= 10 {
        txn.iso8601[..10].to_string()
    } else {
        txn.date.replace('_', "-")[..10.min(txn.date.len())].to_string()
    };

    html! {
        div
            data-error-scope="true"
            id=(format!("transaction-{}", txn.id))
            data-testid="transaction-row-edit"
            onkeydown="if(event.key==='Enter'&&event.target.tagName==='INPUT'){event.preventDefault();this.querySelector('button[hx-put]').click()}"
            class="flex flex-wrap items-center gap-2 px-4 py-3 border-b border-base-300 bg-base-200/70"
        {
            (form_error())
            input type="date" name="date" value=(iso_date) class="input input-bordered input-sm w-32";
            input type="text" name="label" value=(txn.label) class="input input-bordered input-sm flex-1";
            div class="flex items-center gap-1" {
                input
                    type="number"
                    name="amount"
                    value=(cents_input(txn.amount))
                    step="0.01"
                    min="0"
                    class="input input-bordered input-sm w-24";
                select name="amount_mode" class="select select-bordered select-sm" {
                    option value="debit" selected[txn.amount < 0] { "Debit" }
                    option value="credit" selected[txn.amount >= 0] { "Credit" }
                }
            }
            select name="account_id" class="select select-bordered select-sm w-32" {
                @for a in accounts {
                    option value=(a.id) selected[txn.account_id == Some(a.id)] { (a.label) }
                }
            }
            select name="category_id" class="select select-bordered select-sm w-28" {
                option value="0" selected[txn.category_id.is_none()] { "None" }
                @for c in categories {
                    option value=(c.id) selected[txn.category_id == Some(c.id)] { (c.label) }
                }
            }
            button
                type="button"
                hx-put=(format!("/finance/transactions/{}", txn.id))
                hx-include=(format!("#transaction-{} input, #transaction-{} select", txn.id, txn.id))
                hx-target="#transaction-results"
                hx-swap="outerHTML"
                class="btn btn-primary btn-xs"
            {
                "Save"
            }
            button
                type="button"
                hx-get=(format!("/finance/partials/transactions/{}", txn.id))
                hx-target=(format!("#transaction-{}", txn.id))
                hx-swap="outerHTML"
                class="btn btn-ghost btn-xs"
            {
                "Cancel"
            }
        }
    }
}

pub fn transaction_category_recommendation_panel(
    ai_enabled: bool,
    recommendation: Option<&RecommendationResult>,
) -> Markup {
    if !ai_enabled {
        return html! {};
    }
    let apply_onclick = "const form = document.getElementById('transaction-form'); \
        const select = form?.querySelector('select[name=\"category_id\"]'); \
        if (!select) return; \
        select.value = this.dataset.categoryId || '0'; \
        select.dispatchEvent(new Event('change', { bubbles: true }));";

    html! {
        div
            id="transaction-category-recommendation"
            data-testid="transaction-category-recommendation"
            class="flex min-h-9 items-center gap-2 text-sm sm:shrink-0"
        {
            @if let Some(rec) = recommendation.filter(|r| r.has_recommendation()) {
                span class="text-xs font-semibold uppercase tracking-wide cc-subtle" { "Suggested:" }
                span class="text-sm font-medium text-base-content" data-testid="transaction-category-label" {
                    (rec.category_label)
                }
                button
                    type="button"
                    class="btn btn-xs btn-ghost"
                    data-category-id=(rec.category_id.unwrap_or(0))
                    data-testid="transaction-category-apply"
                    onclick=(apply_onclick)
                {
                    "Use"
                }
            }
        }
    }
}

fn transaction_form(fd: &TransactionFormData) -> Markup {
    let ai = fd.ai_enabled;
    let rec_post = ai.then_some("/finance/partials/transactions/recommend-category");
    let rec_target = ai.then_some("#transaction-category-recommendation");
    let rec_swap = ai.then_some("outerHTML");
    let rec_include = ai.then_some(RECOMMEND_INCLUDE);
    let rec_change = ai.then_some("change");
    let rec_delay = ai.then_some("input changed delay:500ms");

    html! {
        div class="cc-crud-panel" {
            h2 class="text-sm font-semibold text-base-content/80" { "Add Transaction" }
            form
                data-error-scope="true"
                id="transaction-form"
                hx-post="/finance/transactions"
                hx-target="#transaction-results"
                hx-swap="outerHTML"
                class="cc-form-stack"
            {
                (form_error())
                input type="hidden" name="account_type" value=(fd.account_type);
                div class="flex flex-col gap-1" {
                    div class="flex items-center justify-between gap-2" {
                        label for="transaction-date" class="label-text" { "Date" }
                        span
                            id="transaction-date-hint"
                            data-testid="transaction-date-hint"
                            class="text-xs font-medium cc-muted"
                        {
                            (date_context_label(&fd.today, None))
                        }
                    }
                    div class="flex items-center gap-2" {
                        div class="join flex min-w-0 flex-1" {
                            button
                                type="button"
                                id="transaction-date-prev"
                                aria-label="Previous day"
                                title="Previous day"
                                class="btn btn-outline join-item px-3"
                                data-testid="transaction-date-prev"
                            {
                                "‹"
                            }
                            input
                                type="date"
                                id="transaction-date"
                                name="date"
                                value=(fd.today)
                                required
                                class="input input-bordered join-item min-w-0 flex-1"
                                hx-post=[rec_post]
                                hx-target=[rec_target]
                                hx-swap=[rec_swap]
                                hx-include=[rec_include]
                                hx-trigger=[rec_change];
                            button
                                type="button"
                                id="transaction-date-next"
                                aria-label="Next day"
                                title="Next day"
                                class="btn btn-outline join-item px-3"
                                data-testid="transaction-date-next"
                            {
                                "›"
                            }
                        }
                        button
                            type="button"
                            id="transaction-date-today"
                            class="btn btn-outline shrink-0"
                            data-testid="transaction-date-today"
                        {
                            "Today"
                        }
                    }
                    div
                        id="transaction-date-notice"
                        data-testid="transaction-date-notice"
                        class="hidden items-center justify-between gap-3 rounded-lg border border-warning/40 bg-warning/10 px-3 py-2 text-xs text-base-content"
                    {
                        span id="transaction-date-notice-text" {}
                        div class="flex shrink-0 gap-2" {
                            button
                                type="button"
                                id="transaction-date-use-today"
                                class="btn btn-xs btn-primary"
                                data-testid="transaction-date-use-today"
                            {
                                "Use today"
                            }
                            button
                                type="button"
                                id="transaction-date-keep"
                                class="btn btn-xs btn-ghost"
                                data-testid="transaction-date-keep"
                            {
                                "Keep date"
                            }
                        }
                    }
                }
                div class="flex flex-col gap-1" {
                    label for="transaction-label" class="label-text" { "Label" }
                    input
                        type="text"
                        id="transaction-label"
                        name="label"
                        placeholder="Description"
                        required
                        class="input input-bordered w-full"
                        hx-post=[rec_post]
                        hx-target=[rec_target]
                        hx-swap=[rec_swap]
                        hx-include=[rec_include]
                        hx-trigger=[rec_delay];
                }
                div class="flex flex-col gap-1" {
                    label for="transaction-amount" class="label-text" { "Amount" }
                    div class="grid gap-3 sm:grid-cols-[minmax(0,1fr)_auto]" {
                        input
                            type="number"
                            id="transaction-amount"
                            name="amount"
                            placeholder="0.00"
                            step="0.01"
                            min="0"
                            required
                            class="input input-bordered w-full"
                            hx-post=[rec_post]
                            hx-target=[rec_target]
                            hx-swap=[rec_swap]
                            hx-include=[rec_include]
                            hx-trigger=[rec_delay];
                        select
                            name="amount_mode"
                            class="select select-bordered w-full"
                            hx-post=[rec_post]
                            hx-target=[rec_target]
                            hx-swap=[rec_swap]
                            hx-include=[rec_include]
                            hx-trigger=[rec_change]
                        {
                            option value="debit" { "Debit" }
                            option value="credit" { "Credit" }
                        }
                    }
                }
                div class="flex flex-col gap-1" {
                    label class="label-text" { "Category" }
                    div class="flex flex-col gap-1" {
                        select
                            name="category_id"
                            class="select select-bordered w-full"
                            hx-post=[rec_post]
                            hx-target=[rec_target]
                            hx-swap=[rec_swap]
                            hx-include=[rec_include]
                            hx-trigger=[rec_change]
                        {
                            option value="0" { "None" }
                            @for c in &fd.categories {
                                option value=(c.id) { (c.label) }
                            }
                        }
                        (transaction_category_recommendation_panel(ai, None))
                    }
                }
                div class="flex flex-col gap-1" {
                    label class="label-text" { "Account" }
                    select
                        name="account_id"
                        required
                        class="select select-bordered w-full"
                        hx-post=[rec_post]
                        hx-target=[rec_target]
                        hx-swap=[rec_swap]
                        hx-include=[rec_include]
                        hx-trigger=[rec_change]
                    {
                        @for a in &fd.accounts {
                            option value=(a.id) selected[a.id == fd.last_account_id] { (a.label) }
                        }
                    }
                }
                div class="cc-form-actions items-center gap-3" {
                    button type="submit" class="btn btn-primary w-full sm:w-auto" { "Add" }
                    span
                        id="transaction-form-status"
                        data-testid="transaction-form-status"
                        class="hidden text-xs cc-muted"
                    {}
                }
            }
        }
    }
}

pub fn transaction_results(groups: &[TransactionGroup], f: &FilterState) -> Markup {
    let all_txns: Vec<Transaction> = groups
        .iter()
        .flat_map(|g| g.transactions.iter().cloned())
        .collect();
    let breakdown = category_breakdown(&all_txns, None);

    html! {
        div id="transaction-results" data-testid="transaction-results" {
            (category_breakdown_panel(&breakdown, f.account_type == "expenses"))
            div class="flex flex-col gap-6" {
                @if groups.is_empty() {
                    div class="rounded-xl border border-dashed border-base-300 p-6 text-sm cc-muted" {
                        "No transactions found."
                    }
                } @else {
                    @for g in groups {
                        @let sub_cls = if g.subtotal < 0 {
                            "text-xs font-mono text-error"
                        } else {
                            "text-xs font-mono text-success"
                        };
                        section data-date=(fmt_date(&g.date)) data-testid="transaction-group" {
                            div class="flex justify-between items-center mb-2" {
                                h2 class="text-xs font-semibold uppercase tracking-widest cc-subtle" {
                                    (fmt_date_with_context(&g.date, None))
                                }
                                span class=(sub_cls) data-testid="transaction-subtotal" {
                                    (cents_display(g.subtotal))
                                }
                            }
                            div class="cc-glass flex flex-col divide-y divide-base-300 rounded-xl" {
                                @for t in &g.transactions {
                                    (transaction_row(t))
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

pub fn transactions_list(
    groups: &[TransactionGroup],
    f: &FilterState,
    categories: &[Category],
) -> Markup {
    let mode = &f.account_type;
    let expenses_cls = if mode == "expenses" {
        "join-item btn btn-sm btn-warning"
    } else {
        "join-item btn btn-sm btn-ghost"
    };
    let nw_cls = if mode == "net_worth" {
        "join-item btn btn-sm btn-success"
    } else {
        "join-item btn btn-sm btn-ghost"
    };

    let build_href = |target_mode: &str| {
        let mut params = vec![
            ("account_type".to_string(), target_mode.to_string()),
            (
                "date_preset".to_string(),
                if f.date_preset.is_empty() {
                    "custom".to_string()
                } else {
                    f.date_preset.clone()
                },
            ),
            ("label".to_string(), f.label.clone()),
        ];
        for &cid in &f.category_ids {
            params.push(("category_id".to_string(), cid.to_string()));
        }
        if !f.date_from.is_empty() {
            params.push(("date_from".to_string(), f.date_from.clone()));
        }
        if !f.date_to.is_empty() {
            params.push(("date_to".to_string(), f.date_to.clone()));
        }
        format!("/finance/transactions?{}", encode_query_owned(&params))
    };

    let mut cat_items: Vec<ChecklistItem<'_>> = categories
        .iter()
        .map(|c| ChecklistItem {
            id: c.id,
            label: &c.label,
        })
        .collect();
    cat_items.push(ChecklistItem {
        id: 0,
        label: "Uncategorized",
    });
    let selected_cats: HashSet<i64> = f.category_ids.iter().copied().collect();

    html! {
        div id="transaction-list" data-testid="transaction-list" {
            div class="join mb-4" {
                a href=(build_href("expenses")) class=(expenses_cls) data-transaction-mode="expenses" { "Expenses" }
                a href=(build_href("net_worth")) class=(nw_cls) data-transaction-mode="net_worth" { "Net Worth" }
            }
            form
                id="transaction-filters"
                hx-get="/finance/partials/transactions"
                hx-trigger="change, input changed delay:300ms from:#label-search"
                hx-sync="#transaction-filters:replace"
                hx-target="#transaction-results"
                hx-swap="outerHTML"
                class="cc-glass relative z-30 rounded-xl p-4 mb-4"
            {
                input type="hidden" name="account_type" value=(mode);
                input type="hidden" name="date_preset" value=(if f.date_preset.is_empty() { "custom" } else { &f.date_preset });
                div class="flex flex-wrap gap-2 mb-3" {
                    @for (val, lbl) in PRESETS {
                        button
                            type="button"
                            data-date-preset=(val)
                            class=(if f.date_preset == *val { "btn btn-xs btn-primary" } else { "btn btn-xs btn-ghost" })
                        {
                            (lbl)
                        }
                    }
                }
                div class="flex flex-wrap gap-3 items-start" {
                    input
                        type="text"
                        name="label"
                        id="label-search"
                        value=(f.label)
                        placeholder="Search label..."
                        class="input input-bordered input-sm flex-1 min-w-40";
                    div class="w-full sm:w-64" {
                        (checklist_filter(
                            "Categories",
                            "category_id",
                            &cat_items,
                            &selected_cats,
                            "transaction-category-filter",
                            "",
                            "All",
                            "All",
                        ))
                    }
                }
                div class="flex gap-3 mt-3" {
                    div class="flex flex-col gap-1 flex-1 min-w-0" {
                        label for="transaction-date-from" class="text-xs cc-muted" { "From" }
                        input
                            type="date"
                            name="date_from"
                            id="transaction-date-from"
                            value=(f.date_from)
                            class="input input-bordered input-sm w-full"
                            onchange="this.form.elements.date_preset.value='custom'";
                    }
                    div class="flex flex-col gap-1 flex-1 min-w-0" {
                        label for="transaction-date-to" class="text-xs cc-muted" { "Through" }
                        input
                            type="date"
                            name="date_to"
                            id="transaction-date-to"
                            value=(f.date_to)
                            class="input input-bordered input-sm w-full"
                            onchange="this.form.elements.date_preset.value='custom'";
                    }
                }
            }
            (transaction_results(groups, f))
        }
    }
}

pub fn transactions_page(
    groups: &[TransactionGroup],
    f: &FilterState,
    categories: &[Category],
    form_data: &TransactionFormData,
) -> Markup {
    let header = html! {
        header class="space-y-2" {
            h1 class="cc-page-title text-4xl font-semibold text-base-content" { "Transactions" }
        }
    };
    crud_page_layout(
        header,
        transaction_form(form_data),
        transactions_list(groups, f, categories),
    )
}
