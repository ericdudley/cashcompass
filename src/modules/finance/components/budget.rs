use std::collections::HashMap;

use maud::{html, Markup};

use crate::modules::finance::format::{cents_diff, cents_dollars, cents_input};
use crate::modules::finance::models::{CategoryBreakdown, CategoryTotal};
use crate::modules::finance::services::budget::{
    transactions_url, BudgetPageData, CategoryBudgetView,
};
use crate::platform::forms::encode_query;

pub fn breakdown_stats(data: &CategoryBreakdown, expenses: bool, compact: bool) -> Markup {
    let stats = [
        (
            if expenses { "Spending" } else { "Outflows" },
            data.spending,
            "spending",
        ),
        (
            if expenses {
                "Refunds / credits"
            } else {
                "Inflows"
            },
            data.credits,
            "credits",
        ),
        (
            if expenses {
                "Net expenses"
            } else {
                "Net change"
            },
            if expenses {
                data.net_expenses()
            } else {
                -data.net_expenses()
            },
            "net",
        ),
    ];

    if compact {
        html! {
            div class="flex flex-wrap gap-x-5 gap-y-1 text-sm" {
                @for (label, amount, key) in stats {
                    span {
                        span class="cc-muted" { (label) ": " }
                        span
                            class="font-mono font-semibold tabular-nums"
                            data-testid=(format!("category-total-{key}"))
                        {
                            (cents_dollars(amount))
                        }
                    }
                }
            }
        }
    } else {
        html! {
            div class="grid gap-3 sm:grid-cols-3" {
                @for (label, amount, key) in stats {
                    div class="min-w-0 rounded-xl bg-base-200/60 p-3" {
                        p class="text-xs cc-muted" { (label) }
                        p
                            class="text-xl sm:text-2xl font-semibold font-mono tabular-nums"
                            data-testid=(format!("category-total-{key}"))
                        {
                            (cents_dollars(amount))
                        }
                    }
                }
            }
        }
    }
}

pub fn category_breakdown_panel(data: &CategoryBreakdown, expenses: bool) -> Markup {
    let tx_noun = if data.count == 1 {
        "transaction"
    } else {
        "transactions"
    };
    let headers = [
        "Category",
        if expenses {
            "Net expenses"
        } else {
            "Net change"
        },
        "Count",
        if expenses { "Spending" } else { "Outflows" },
        if expenses { "Credits" } else { "Inflows" },
        if expenses {
            "Share of spending"
        } else {
            "Share of outflows"
        },
    ];

    html! {
        details
            class="cc-glass rounded-xl p-4 mb-4 group"
            id="transaction-category-breakdown"
            data-testid="transaction-category-breakdown"
        {
            summary
                class="list-none cursor-pointer space-y-2 rounded focus-visible:outline focus-visible:outline-2 focus-visible:outline-primary"
                data-testid="category-breakdown-toggle"
            {
                div class="flex items-center justify-between gap-3" {
                    div class="flex flex-wrap items-center gap-x-3 gap-y-1" {
                        h2 class="text-sm font-semibold" { "Category breakdown" }
                        span class="text-xs cc-muted" { (data.count) " " (tx_noun) }
                    }
                    span class="text-xs text-primary shrink-0" {
                        span class="group-open:hidden" { "Show categories" }
                        span class="hidden group-open:inline" { "Hide categories" }
                        span class="inline-block transition-transform group-open:rotate-90" aria-hidden="true" { " ▸" }
                    }
                }
                (breakdown_stats(data, expenses, true))
            }
            div class="space-y-3 mt-3 pt-3 border-t border-base-300" {
                p class="text-xs cc-muted" {
                    "Totals follow the selected dates, categories, and search."
                }
                @if !data.rows.is_empty() {
                    div class="overflow-x-auto" {
                        table class="table table-sm w-full" {
                            thead {
                                tr {
                                    @for (idx, h) in headers.iter().enumerate() {
                                        th class=(if idx > 0 { "text-right" } else { "" }) { (h) }
                                    }
                                }
                            }
                            tbody {
                                @for row in &data.rows {
                                    @let share = if data.spending != 0 {
                                        (row.spending as f64) * 100.0 / (data.spending as f64)
                                    } else {
                                        0.0
                                    };
                                    @let net_val = if expenses { row.net_expenses() } else { -row.net_expenses() };
                                    tr
                                        data-category-id=(row.category_id.unwrap_or(0))
                                        data-testid="category-breakdown-row"
                                    {
                                        td class="font-medium max-w-48 break-words whitespace-normal" { (row.label) }
                                        td class="text-right font-mono font-medium" data-testid="category-net" {
                                            (cents_dollars(net_val))
                                        }
                                        td class="text-right tabular-nums" { (row.count) }
                                        td class="text-right font-mono" { (cents_dollars(row.spending)) }
                                        td class="text-right font-mono" { (cents_dollars(row.credits)) }
                                        td class="text-right tabular-nums" { (format!("{share:.1}%")) }
                                    }
                                }
                            }
                        }
                    }
                } @else {
                    p class="text-sm cc-muted py-2" { "No category activity for these filters." }
                }
                p class="text-xs cc-subtle" {
                    @if expenses {
                        "Net expenses = spending − refunds / credits. Shares use spending before credits."
                    } @else {
                        "Net change = inflows − outflows. Shares use outflows."
                    }
                }
            }
        }
    }
}

pub fn remaining_label(remaining: i64) -> String {
    if remaining < 0 {
        format!("Over by {}", cents_dollars(-remaining))
    } else {
        format!("{} remaining", cents_dollars(remaining))
    }
}

pub fn context_url(data: &BudgetPageData) -> String {
    let year_s = format!("{:04}", data.year);
    let qs = encode_query(&[
        ("view", data.view.as_str()),
        ("month", data.month.as_str()),
        ("year", year_s.as_str()),
    ]);
    format!("/finance/budget?{qs}")
}

fn combined_bar(budget: &CategoryBudgetView, annual: bool) -> Markup {
    let bar = if annual {
        &budget.annual_bar
    } else {
        &budget.bar
    };
    let remaining = if annual {
        budget.annual_remaining.unwrap_or(0)
    } else {
        budget.remaining.unwrap_or(0)
    };
    let spent = if annual {
        budget.annual_expenses
    } else {
        budget.monthly_expenses
    };
    let seg_label = |key: &str| match key {
        "spent" => "Spent",
        "monthly" => {
            if annual {
                "Remaining"
            } else {
                "Monthly left"
            }
        }
        "rollover" => "Rollover left",
        _ => "",
    };

    let mut desc_parts: Vec<String> = bar
        .segments
        .iter()
        .map(|p| {
            let amt = if p.key == "spent" { spent } else { p.amount };
            format!("{} {}", seg_label(p.key), cents_dollars(amt))
        })
        .collect();
    if remaining < 0 {
        desc_parts.push(remaining_label(remaining));
    }
    if spent < 0 {
        desc_parts.push(format!("{} net credits", cents_dollars(-spent)));
    }
    let pace = if annual { budget.pace } else { None };
    if let Some(p) = pace {
        desc_parts.push(format!("{:.1}% of calendar year elapsed", p * 100.0));
    }
    let description = if desc_parts.is_empty() {
        "No positive allowance".to_string()
    } else {
        desc_parts.join("; ")
    };

    html! {
        div class="space-y-2" {
            div
                class="cc-budget-meter"
                role="img"
                aria-label=(format!("{}: {description}", budget.label))
                data-testid="budget-bar"
            {
                div class="cc-budget-track" {
                    @for part in &bar.segments {
                        @let seg_cls = format!(
                            "cc-budget-segment cc-budget-{}{}",
                            part.key,
                            if remaining < 0 { " cc-budget-over" } else { "" }
                        );
                        div
                            class=(seg_cls)
                            style=(format!("width:{:.6}%", part.percent))
                            data-testid=(format!("budget-segment-{}", part.key))
                        {}
                    }
                    @if bar.segments.is_empty() && remaining < 0 {
                        div class="cc-budget-segment cc-budget-over" style="width:100%" {}
                    }
                }
                @if !annual {
                    @if let Some(boundary) = bar.boundary {
                        span class="cc-budget-marker" style=(format!("left:{boundary:.6}%")) aria-hidden="true" {}
                    }
                }
                @if let Some(p) = pace {
                    span
                        class="cc-budget-marker cc-budget-pace"
                        style=(format!("left:{:.6}%", p * 100.0))
                        aria-hidden="true"
                        data-testid="budget-pace-marker"
                    {}
                }
            }
            div class="flex flex-wrap gap-x-4 gap-y-1 text-xs" data-testid="budget-bar-labels" {
                @for part in &bar.segments {
                    @let amt = if part.key == "spent" { spent } else { part.amount };
                    @let swatch_cls = format!(
                        "cc-budget-swatch cc-budget-{}{}",
                        part.key,
                        if remaining < 0 && part.key == "spent" { " cc-budget-over" } else { "" }
                    );
                    span {
                        span class=(swatch_cls) {}
                        (seg_label(part.key)) " " (cents_dollars(amt))
                    }
                }
            }
            @if let (Some(p), Some(pace_amt)) = (pace, budget.pace_amount_cents) {
                p class="text-xs cc-muted" data-testid="budget-pace-label" {
                    "Even-spending pace: " (format!("{:.0}%", p * 100.0)) " of year · " (cents_dollars(pace_amt))
                }
            }
        }
    }
}

fn budget_card(budget: &CategoryBudgetView, data: &BudgetPageData, annual_flag: bool) -> Markup {
    let annual = annual_flag || budget.period == "annual";
    let amount = if annual {
        budget.annual_limit
    } else {
        budget.contribution
    };
    let remaining = if annual {
        budget.annual_remaining
    } else {
        budget.remaining
    };
    let spent = if annual {
        budget.annual_expenses
    } else {
        budget.monthly_expenses
    };
    let cutoff = if annual {
        budget.annual_as_of.as_deref()
    } else {
        budget.monthly_as_of.as_deref()
    };
    let planned = cutoff.is_none();
    let start = if annual {
        format!("{:04}-01-01", data.year)
    } else {
        format!("{}-01", data.month)
    };
    let subtitle = if budget.period == "annual" {
        "Annual"
    } else if annual {
        "Annualized monthly"
    } else {
        "Monthly"
    };
    let status = match amount {
        None => "No budget set".to_string(),
        Some(a) if planned => format!("Planned {}", cents_dollars(a)),
        Some(_) => remaining_label(remaining.unwrap_or(0)),
    };
    let status_cls = if remaining.is_some_and(|r| r < 0) && !planned {
        "text-xl font-semibold font-mono break-words text-error"
    } else {
        "text-xl font-semibold font-mono break-words"
    };

    let mut details: Vec<(&str, i64)> = vec![("Net spending", spent)];
    if annual {
        if let Some(a) = amount {
            details.push(("Annual budget", a));
        }
    } else if let Some(a) = amount {
        details.push(("Monthly contribution", a));
        details.push(("Rollover into this month", budget.rollover));
        details.push(("Available this month", budget.available.unwrap_or(0)));
    }

    let year_s = format!("{:04}", data.year);
    let edit_qs = encode_query(&[
        ("view", data.view.as_str()),
        ("month", data.month.as_str()),
        ("year", year_s.as_str()),
    ]);
    let edit_url = format!(
        "/finance/budget/categories/{}/edit?{edit_qs}",
        budget.category_id.unwrap_or(0)
    );

    html! {
        article
            class="cc-glass rounded-xl p-5 space-y-3 min-w-0"
            data-testid="budget-limit-card"
            data-category-id=(budget.category_id.unwrap_or(0))
            data-period=(budget.period)
            data-representation=(if annual { "annual" } else { "monthly" })
        {
            div class="flex justify-between gap-3 items-start" {
                div {
                    h3 class="font-semibold break-words" { (budget.label) }
                    p class="text-xs cc-muted" { (subtitle) }
                }
                a
                    href=(edit_url)
                    class="btn btn-ghost btn-xs shrink-0"
                    aria-label=(format!("Edit {} budget", budget.label))
                {
                    "Edit budget"
                }
            }
            p class=(status_cls) data-testid="budget-limit-status" role="status" { (status) }
            @if amount.is_some() && !planned {
                (combined_bar(budget, annual))
            }
            @if let Some(a) = amount {
                p class="text-sm cc-muted" data-testid="budget-allowance" {
                    @if annual {
                        (cents_dollars(a)) " annual budget"
                    } @else if budget.rollover > 0 {
                        (cents_dollars(a)) " this month + " (cents_dollars(budget.rollover)) " rollover"
                    } @else {
                        (cents_dollars(a)) " this month"
                    }
                }
            }
            @if !annual && budget.rollover < 0 {
                p class="text-xs cc-muted" {
                    (cents_dollars(-budget.rollover)) " carried overspend reduces this month's allowance."
                }
            }
            @if !annual {
                @if let (Some(a), Some(avail)) = (amount, budget.available) {
                    @if budget.rollover > 0 && a < spent && spent <= avail {
                        p class="text-xs cc-muted" data-testid="budget-using-rollover" { "Using rollover" }
                    }
                }
            }
            @if spent < 0 {
                p class="text-xs cc-muted" { "Includes " (cents_dollars(-spent)) " net credits." }
            }
            @if let Some(cut) = cutoff {
                a
                    href=(transactions_url(&data.month, budget.category_id, true, &start, cut))
                    class="text-xs link link-hover cc-muted"
                    data-testid="budget-drilldown"
                {
                    "Net spending through " (cut)
                }
            } @else {
                p class="text-xs cc-muted" {
                    "Planned period · spending progress starts when this period begins."
                }
            }
            details {
                summary class="cursor-pointer text-sm cc-muted" { "Budget details" }
                dl class="text-sm space-y-2 mt-3" {
                    @for (lbl, val) in details {
                        div class="flex flex-wrap justify-between gap-x-3 gap-y-1" {
                            dt class="cc-muted" { (lbl) }
                            dd class="font-mono" { (cents_dollars(val)) }
                        }
                    }
                }
                @if annual && budget.period == "monthly" {
                    p class="text-xs cc-muted mt-3" {
                        "Sum of scheduled monthly contributions; rollover is excluded."
                    }
                }
                @if !annual {
                    p class="text-xs cc-muted mt-3" {
                        @if budget.rollover_enabled {
                            "Rollover on · balances reset each January"
                        } @else {
                            "Rollover off · each month starts fresh"
                        }
                    }
                }
                @if !annual {
                    @if let Some(nc) = &budget.next_change {
                        p class="text-xs cc-muted mt-3" data-testid="budget-next-change" {
                            "Next contribution change: " (nc.month) " · "
                            @if let Some(amt) = nc.amount_cents {
                                (cents_dollars(amt)) "/month"
                            } @else {
                                "Tracking stops"
                            }
                        }
                    }
                    @if let Some(nr) = &budget.next_rollover {
                        p class="text-xs cc-muted mt-2" {
                            "Next rollover change: " (nr.month) " · " (if nr.enabled { "On" } else { "Off" })
                        }
                    }
                }
                @if let Some(np) = &budget.next_plan {
                    p class="text-xs cc-muted mt-2" {
                        "Next plan: " (np.year) " · " (np.period)
                        @if let Some(amt) = np.annual_amount_cents {
                            " · " (cents_dollars(amt))
                        }
                    }
                }
            }
        }
    }
}

fn budget_group(
    title: &str,
    budgets: &[&CategoryBudgetView],
    data: &BudgetPageData,
    annual: bool,
) -> Markup {
    if budgets.is_empty() {
        return html! {};
    }
    let tracked: Vec<&&CategoryBudgetView> = budgets
        .iter()
        .filter(|b| {
            if annual {
                b.annual_limit.is_some()
            } else {
                b.contribution.is_some()
            }
        })
        .collect();
    let total: i64 = tracked
        .iter()
        .map(|b| {
            if annual {
                b.annual_limit.unwrap_or(0)
            } else {
                b.contribution.unwrap_or(0)
            }
        })
        .sum();
    let remaining: i64 = tracked
        .iter()
        .map(|b| {
            if annual {
                b.annual_remaining.unwrap_or(0)
            } else {
                b.remaining.unwrap_or(0)
            }
        })
        .sum();
    let planned = if annual {
        data.annual_cutoff.is_none()
    } else {
        data.report_end.is_none()
    };
    let summary_text = {
        let mut s = format!(
            "{}: {}",
            if annual {
                "Annual plan"
            } else {
                "Monthly plan"
            },
            cents_dollars(total)
        );
        if !tracked.is_empty() && !planned {
            s.push_str(&format!(" · {}", remaining_label(remaining)));
        }
        s
    };

    html! {
        section
            class="space-y-4"
            data-testid=(if annual { "budget-annual-group" } else { "budget-monthly-group" })
        {
            div class="space-y-1" {
                h2 class="text-xl font-semibold" { (title) }
                p
                    class="text-sm cc-muted font-mono"
                    data-testid=(if annual { "budget-annual-summary" } else { "budget-monthly-summary" })
                {
                    (summary_text)
                }
            }
            div class="grid gap-4 sm:grid-cols-2 xl:grid-cols-3" {
                @for b in budgets {
                    (budget_card(b, data, annual))
                }
            }
        }
    }
}

fn budget_expenses(data: &BudgetPageData) -> Markup {
    let breakdown = &data.breakdown;
    let prior_map: HashMap<Option<i64>, &CategoryTotal> = data
        .previous_breakdown
        .rows
        .iter()
        .map(|r| (r.category_id, r))
        .collect();
    let current_map: HashMap<Option<i64>, &CategoryTotal> =
        breakdown.rows.iter().map(|r| (r.category_id, r)).collect();

    let mut merged: HashMap<Option<i64>, &CategoryTotal> = prior_map.clone();
    for (&k, &v) in &current_map {
        merged.insert(k, v);
    }
    let mut rows: Vec<&CategoryTotal> = merged.into_values().collect();
    rows.sort_by(|a, b| {
        let a_net = current_map
            .get(&a.category_id)
            .map(|r| r.net_expenses())
            .unwrap_or(0);
        let b_net = current_map
            .get(&b.category_id)
            .map(|r| r.net_expenses())
            .unwrap_or(0);
        b_net
            .cmp(&a_net)
            .then_with(|| a.label.to_lowercase().cmp(&b.label.to_lowercase()))
            .then_with(|| a.category_id.unwrap_or(0).cmp(&b.category_id.unwrap_or(0)))
    });

    let prev_col_label = if data.view == "annual" {
        "Previous year"
    } else {
        "Previous month"
    };
    let headers = [
        "Category",
        "Net expenses",
        "Spending",
        "Credits",
        "Share of spending",
        prev_col_label,
        "Change",
    ];

    html! {
        section class="cc-glass rounded-2xl p-5 space-y-4" data-testid="budget-categories" {
            h2 class="text-xl font-semibold" { "Expenses by category" }
            p class="text-sm cc-muted" {
                "Net expenses = spending − refunds / credits. Shares use spending before credits."
            }
            @if breakdown.count == 0 {
                p class="text-sm cc-muted" data-testid="budget-empty" {
                    "No expenses recorded this period. Add transactions to start tracking your spending."
                }
            }
            div class="overflow-x-auto" {
                table class="table w-full" {
                    thead {
                        tr {
                            @for (idx, h) in headers.iter().enumerate() {
                                th class=(if idx > 0 { "text-right" } else { "" }) { (h) }
                            }
                        }
                    }
                    tbody {
                        @for row in rows {
                            @let now = current_map.get(&row.category_id).copied();
                            @let before = prior_map.get(&row.category_id).copied();
                            @let (spending, credits, net, count) = match now {
                                Some(n) => (n.spending, n.credits, n.net_expenses(), n.count),
                                None => (0, 0, 0, 0),
                            };
                            @let previous_net = before.map(|b| b.net_expenses()).unwrap_or(0);
                            @let share = if breakdown.spending != 0 {
                                (spending as f64) * 100.0 / (breakdown.spending as f64)
                            } else {
                                0.0
                            };
                            tr data-category-id=(row.category_id.unwrap_or(0)) data-testid="budget-category-row" {
                                td class="min-w-40 max-w-64 whitespace-normal break-words" {
                                    @if let Some(ref end) = data.report_end {
                                        a
                                            href=(transactions_url(&data.month, row.category_id, true, &data.report_start, end))
                                            class="link link-hover font-semibold"
                                        {
                                            (row.label)
                                        }
                                    } @else {
                                        (row.label)
                                    }
                                    div class="text-xs cc-muted mt-1" { (count) " transactions" }
                                }
                                td class="text-right font-mono font-semibold" data-testid="budget-category-net" {
                                    (cents_dollars(net))
                                }
                                td class="text-right font-mono" data-testid="budget-category-spending" {
                                    (cents_dollars(spending))
                                }
                                td class="text-right font-mono" { (cents_dollars(credits)) }
                                td {
                                    div class="text-right text-xs mb-1" { (format!("{share:.1}%")) }
                                    progress
                                        value=(format!("{share:.2}"))
                                        max="100"
                                        class="progress progress-primary w-24"
                                        aria-label=(format!("{}: {share:.1}% of spending", row.label))
                                    {}
                                }
                                td class="text-right font-mono cc-muted" { (cents_dollars(previous_net)) }
                                td class="text-right font-mono" data-testid="budget-category-change" {
                                    (cents_diff(net - previous_net))
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

pub fn budget_page(data: &BudgetPageData, saved: bool) -> Markup {
    let annual = data.view == "annual";
    let year = data.year;
    let month = &data.month;
    let period_label = if annual {
        year.to_string()
    } else {
        data.month_label.clone()
    };

    let prev_url = if annual {
        (year > 1).then(|| format!("/finance/budget?view=annual&year={:04}", year - 1))
    } else {
        (!data.previous_month.is_empty())
            .then(|| format!("/finance/budget?month={}", data.previous_month))
    };
    let next_url = if annual {
        (year < 9999).then(|| format!("/finance/budget?view=annual&year={:04}", year + 1))
    } else {
        (!data.next_month.is_empty()).then(|| format!("/finance/budget?month={}", data.next_month))
    };

    let monthly_budgets: Vec<&CategoryBudgetView> = data
        .budgets
        .iter()
        .filter(|b| b.period == "monthly")
        .collect();
    let annual_budgets: Vec<&CategoryBudgetView> = data
        .budgets
        .iter()
        .filter(|b| b.period == "annual")
        .collect();
    let delta = data.breakdown.net_expenses() - data.previous_breakdown.net_expenses();

    html! {
        header class="flex flex-wrap justify-between items-center gap-4" {
            div {
                h1 class="cc-page-title text-4xl font-semibold" { "Budget" }
                p class="cc-muted mt-2" { "Your spending, at the pace you plan it." }
            }
            @if data.report_end.is_some() {
                a href=(data.transactions_url) class="btn btn-outline btn-sm" { "View transactions" }
            }
        }
        nav class="flex gap-2" aria-label="Budget view" {
            a
                href=(format!("/finance/budget?month={month}"))
                class=(if annual { "btn btn-sm btn-ghost" } else { "btn btn-sm btn-primary" })
                aria-current=[(!annual).then_some("page")]
            {
                "Monthly"
            }
            a
                href=(format!("/finance/budget?view=annual&year={year:04}&month={month}"))
                class=(if annual { "btn btn-sm btn-primary" } else { "btn btn-sm btn-ghost" })
                aria-current=[annual.then_some("page")]
            {
                "Annual"
            }
        }
        section class="cc-glass rounded-2xl p-5 space-y-4" {
            div class="flex flex-wrap justify-between items-center gap-4" {
                h2 class="text-2xl font-semibold" data-testid="budget-month-label" { (period_label) }
                div class="flex flex-wrap items-center gap-2" {
                    @if let Some(url) = prev_url {
                        a
                            href=(url)
                            class="btn btn-ghost btn-sm"
                            aria-label=(if annual { "Previous year" } else { "Previous month" })
                        {
                            "← Previous"
                        }
                    }
                    form action="/finance/budget" method="get" class="flex gap-2" {
                        input type="hidden" name="view" value=(data.view);
                        @if annual {
                            label for="budget-year" class="sr-only" { "Year" }
                            input
                                type="number"
                                id="budget-year"
                                name="year"
                                value=(year)
                                min="1"
                                max="9999"
                                required
                                class="input input-bordered input-sm w-40";
                        } @else {
                            label for="budget-month" class="sr-only" { "Month" }
                            input
                                type="month"
                                id="budget-month"
                                name="month"
                                value=(month)
                                min="0001-01"
                                max="9999-12"
                                required
                                class="input input-bordered input-sm w-40";
                        }
                        button type="submit" class="btn btn-primary btn-sm" { "Go" }
                    }
                    @if let Some(url) = next_url {
                        a
                            href=(url)
                            class="btn btn-ghost btn-sm"
                            aria-label=(if annual { "Next year" } else { "Next month" })
                        {
                            "Next →"
                        }
                    }
                }
            }
            p class="text-sm cc-muted" data-testid="budget-cutoff" {
                @if let Some(ref end) = data.report_end {
                    "All expense accounts · Net worth activity excluded · Through " (end)
                } @else {
                    "Planned period · future-dated spending is excluded"
                }
            }
            (breakdown_stats(&data.breakdown, true, false))
            p class="text-sm cc-muted" data-testid="budget-month-change" {
                (cents_diff(delta)) " in net expenses compared with the previous " (if annual { "year" } else { "month" }) "."
            }
        }
        @if saved {
            div role="status" class="alert alert-success" data-testid="budget-saved" { "Budget saved." }
        }
        @if annual {
            (budget_group("Annual budgets", &annual_budgets, data, true))
            (budget_group("Annualized monthly budgets", &monthly_budgets, data, true))
        } @else {
            (budget_group("Monthly budgets", &monthly_budgets, data, false))
            (budget_group("Annual budgets", &annual_budgets, data, true))
        }
        (budget_expenses(data))
    }
}

pub fn budget_edit(data: &BudgetPageData, budget: &CategoryBudgetView) -> Markup {
    let annual = budget.period == "annual";
    let amount = if annual {
        budget.annual_limit
    } else {
        budget.contribution
    };
    let amount_str = amount.map(cents_input).unwrap_or_default();
    let year_s = format!("{:04}", data.year);

    html! {
        header class="space-y-2" {
            h1 class="cc-page-title text-3xl font-semibold" { "Edit " (budget.label) " budget" }
        }
        form
            action=(format!("/finance/budget/categories/{}", budget.category_id.unwrap_or(0)))
            method="post"
            class="cc-glass rounded-xl p-5 space-y-5 max-w-xl"
            data-testid="budget-edit-form"
        {
            input type="hidden" name="view" value=(data.view);
            input type="hidden" name="month" value=(data.month);
            input type="hidden" name="year" value=(year_s);
            div class="space-y-2" {
                label for="budget-type" class="text-sm" { "Budget type" }
                select
                    id="budget-type"
                    name="period"
                    class="select select-bordered w-full"
                    data-initial-period=(budget.period)
                {
                    option value="monthly" selected[!annual] { "Monthly" }
                    option value="annual" selected[annual] { "Annual" }
                }
            }
            div class="space-y-2" {
                label for="budget-amount" id="budget-amount-label" class="text-sm" {
                    (if annual { "Annual amount ($)" } else { "Monthly amount ($)" })
                }
                input
                    type="number"
                    name="amount"
                    id="budget-amount"
                    value=(amount_str)
                    min="0"
                    step="0.01"
                    class="input input-bordered w-full"
                    data-initial-amount=(amount_str);
            }
            div class=(if annual { "space-y-3 hidden" } else { "space-y-3" }) data-monthly-only="true" {
                label for="budget-effective-month" class="text-sm" { "Effective month" }
                input
                    type="month"
                    name="effective_month"
                    id="budget-effective-month"
                    value=(data.month)
                    min=(format!("{year_s}-01"))
                    max=(format!("{year_s}-12"))
                    class="input input-bordered w-full";
                label class="flex items-start gap-3 text-sm" {
                    input
                        type="checkbox"
                        name="rollover"
                        value="true"
                        checked[budget.rollover_enabled]
                        class="checkbox checkbox-sm";
                    span { "Carry unused funds and deficits into the next month" }
                }
                p class="text-sm cc-muted" {
                    "Amount and rollover changes apply from the effective month until their next saved change. Enabling rollover starts with zero carry-in; disabling clears it."
                }
            }
            p class="text-sm cc-muted" {
                "Type changes apply to the whole of " (data.year) " and inherit into later years. Converting to monthly starts its amount in January; later scheduled changes are preserved."
            }
            p class="text-sm cc-muted" {
                "Annual amounts replace the full " (data.year) " limit, including earlier spending, and inherit into later years. Blank stops tracking; zero is an active budget."
            }
            @if let Some(nc) = &budget.next_change {
                p class="text-sm cc-muted" { "Next saved contribution: " (nc.month) }
            }
            @if let Some(np) = &budget.next_plan {
                p class="text-sm cc-muted" { "Next saved plan: " (np.year) " · " (np.period) }
            }
            div class="flex gap-3" {
                button type="submit" class="btn btn-primary" { "Save budget" }
                a href=(context_url(data)) class="btn btn-ghost" { "Cancel" }
            }
        }
    }
}
