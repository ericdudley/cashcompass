use std::collections::HashSet;

use maud::{html, Markup, PreEscaped};

use crate::modules::finance::components::filter_controls::{checklist_filter, ChecklistItem};
use crate::modules::finance::services::dashboard::{
    DashboardViewModel, YAxisTick, YearMarker, DATE_PRESETS, NET_WORTH_VIEWS,
};

fn y_axis_grid(ticks: &[YAxisTick], height_cls: &str) -> Markup {
    if ticks.is_empty() {
        return html! {};
    }
    html! {
        div aria-hidden="true" class=(format!("cc-chart-y-grid {height_cls}")) {
            @for tick in ticks {
                div style=(tick.bottom_style) class="cc-chart-y-tick" {}
            }
        }
    }
}

fn y_axis_labels(ticks: &[YAxisTick], height_cls: &str) -> Markup {
    if ticks.is_empty() {
        return html! {};
    }
    html! {
        div aria-hidden="true" class=(format!("cc-chart-y-labels {height_cls}")) {
            @for tick in ticks {
                div style=(tick.bottom_style) class="cc-chart-y-label-row" {
                    span class="cc-chart-y-label" { (tick.label) }
                }
            }
        }
    }
}

fn year_marker_overlay(markers: &[YearMarker], testid: &str, height_cls: &str) -> Markup {
    if markers.is_empty() {
        return html! {};
    }
    html! {
        div data-testid=(testid) class=(format!("absolute inset-0 {height_cls} pointer-events-none z-0")) {
            @for m in markers {
                div style=(m.left_style) class="absolute top-0 bottom-0 border-l border-base-content/35" {
                    div data-year-marker-label=(m.value_label) class="absolute top-1 left-1 leading-tight" {
                        span class="block text-[10px] font-medium text-base-content/70" { (m.year) }
                        @if !m.value.is_empty() {
                            span
                                title=(m.value_label)
                                data-year-marker-value=(m.value)
                                class="block text-[10px] font-medium text-base-content/60 whitespace-nowrap"
                            {
                                (m.value)
                            }
                        }
                    }
                }
            }
        }
    }
}

fn trailing_avg_svg(points: &str, series_kind: &str, testid: &str, height_cls: &str) -> Markup {
    let svg_str = format!(
        r#"<svg viewBox="0 0 100 100" preserveAspectRatio="none" data-testid="{testid}" class="absolute inset-0 {height_cls} w-full text-warning pointer-events-none"><polyline points="{points}" fill="none" stroke="currentColor" stroke-width="2.5" vector-effect="non-scaling-stroke" data-series-kind="{series_kind}"></polyline></svg>"#
    );
    html! { (PreEscaped(svg_str)) }
}

fn expense_trailing_average_overlay(data: &DashboardViewModel) -> Markup {
    if data.expense_trailing_avg_points.is_empty() {
        return html! {};
    }
    html! {
        div data-testid="expense-trailing-average-points" class="absolute inset-0 h-44 w-full text-warning pointer-events-none z-20" {
            (trailing_avg_svg(
                &data.expense_trailing_avg_points,
                "expense-trailing-average",
                "expense-trailing-average-line",
                "h-44",
            ))
            @for (idx, pt) in data.expense_trailing_avg_points.split_whitespace().enumerate() {
                @if let Some((x, y)) = pt.split_once(',') {
                    @if let Some(bar) = data.expense_bars.get(idx) {
                        div
                            style=(format!("left:{x}%; top:{y}%"))
                            tabindex="0"
                            aria-label=(format!("{} 12-month average {}", bar.month, bar.trailing_avg_fmt))
                            data-trailing-avg-label=(bar.trailing_avg_fmt)
                            class="group absolute -translate-x-1/2 -translate-y-1/2 cursor-default pointer-events-auto focus:outline-none"
                        {
                            span class="block h-1.5 w-1.5 rounded-full bg-warning/75 ring-1 ring-base-100/80" {}
                            span class="absolute bottom-full left-1/2 mb-2 -translate-x-1/2 rounded bg-base-300 px-2 py-1 text-xs text-base-content whitespace-nowrap opacity-0 shadow-lg transition-opacity group-hover:opacity-100 group-focus-within:opacity-100" {
                                (bar.month) ": " (bar.trailing_avg_fmt)
                            }
                        }
                    }
                }
            }
        }
    }
}

fn net_worth_trailing_average_overlay(data: &DashboardViewModel) -> Markup {
    if data.nw_trailing_avg_points.is_empty() {
        return html! {};
    }
    html! {
        div data-testid="net-worth-trailing-average-points" class="absolute inset-0 h-48 w-full text-warning pointer-events-none z-20" {
            (trailing_avg_svg(
                &data.nw_trailing_avg_points,
                "net-worth-trailing-average",
                "net-worth-trailing-average-line",
                "h-48",
            ))
            @for (idx, pt) in data.nw_trailing_avg_points.split_whitespace().enumerate() {
                @if let Some((x, y)) = pt.split_once(',') {
                    @if let (Some(bar), Some(val)) = (data.nw_chart_bars.get(idx), data.nw_trailing_avg_values.get(idx)) {
                        div
                            style=(format!("left:{x}%; top:{y}%"))
                            tabindex="0"
                            aria-label=(format!("{} 12-month average net worth {val}", bar.month))
                            data-nw-trailing-avg-label=(val)
                            class="group absolute -translate-x-1/2 -translate-y-1/2 cursor-default pointer-events-auto focus:outline-none"
                        {
                            span class="block h-1.5 w-1.5 rounded-full bg-warning/75 ring-1 ring-base-100/80" {}
                            span class="absolute bottom-full left-1/2 mb-2 -translate-x-1/2 rounded bg-base-300 px-2 py-1 text-xs text-base-content whitespace-nowrap opacity-0 shadow-lg transition-opacity group-hover:opacity-100 group-focus-within:opacity-100" {
                                (bar.month) ": " (val)
                            }
                        }
                    }
                }
            }
        }
    }
}

fn delta_text_cls(positive: Option<bool>) -> &'static str {
    match positive {
        Some(true) => "text-success",
        Some(false) => "text-error",
        None => "cc-muted",
    }
}

fn dashboard_filters(data: &DashboardViewModel) -> Markup {
    let f = &data.filters;
    let cat_set: HashSet<i64> = f.category_ids.iter().copied().collect();
    let exp_set: HashSet<i64> = f.expense_account_ids.iter().copied().collect();
    let nw_set: HashSet<i64> = f.net_worth_account_ids.iter().copied().collect();

    let exp_items: Vec<ChecklistItem<'_>> = data
        .expense_accounts
        .iter()
        .map(|a| ChecklistItem {
            id: a.id,
            label: &a.label,
        })
        .collect();
    let cat_items: Vec<ChecklistItem<'_>> = data
        .categories
        .iter()
        .map(|c| ChecklistItem {
            id: c.id,
            label: &c.label,
        })
        .collect();
    let nw_items: Vec<ChecklistItem<'_>> = data
        .net_worth_accounts
        .iter()
        .map(|a| ChecklistItem {
            id: a.id,
            label: &a.label,
        })
        .collect();

    let is_custom = f.date_preset == "custom";
    let date_fields_cls = if is_custom {
        "grid grid-cols-1 sm:grid-cols-2 gap-3"
    } else {
        "grid grid-cols-1 sm:grid-cols-2 gap-3 hidden"
    };

    html! {
        div id="dashboard-filter-overlay" class="cc-dashboard-filter-overlay" {
            div class="cc-dashboard-filter-backdrop" {}
            form
                method="get"
                action="/finance/dashboard"
                hx-get="/finance/dashboard"
                hx-target="#dashboard-content"
                hx-swap="outerHTML"
                hx-push-url="true"
                data-testid="dashboard-filters"
                class="cc-dashboard-filter-panel cc-glass"
            {
                div class="flex items-center justify-between gap-4 px-5 py-4 border-b border-base-300/70" {
                    h2 class="text-lg font-semibold text-base-content" { "Dashboard Filters" }
                    button
                        type="button"
                        onclick="document.getElementById('dashboard-filter-overlay')?.classList.remove('cc-open')"
                        class="btn btn-sm btn-ghost"
                    {
                        "Close"
                    }
                }
                div class="cc-dashboard-filter-body" {
                    label class="form-control" {
                        span class="text-xs font-medium cc-muted" { "Range" }
                        select
                            name="date_preset"
                            data-dashboard-date-preset="true"
                            class="select select-bordered select-sm w-full"
                        {
                            @for (val, lbl) in DATE_PRESETS {
                                option value=(val) selected[f.date_preset == *val] { (lbl) }
                            }
                        }
                    }
                    div data-dashboard-date-fields="true" class=(date_fields_cls) {
                        label class="form-control" {
                            span class="text-xs font-medium cc-muted" { "From" }
                            input
                                type="date"
                                name="date_from"
                                value=(f.date_from_display)
                                disabled[!is_custom]
                                data-dashboard-custom-date="true"
                                class="input input-bordered input-sm w-full";
                        }
                        label class="form-control" {
                            span class="text-xs font-medium cc-muted" { "To" }
                            input
                                type="date"
                                name="date_to"
                                value=(f.date_to_display)
                                disabled[!is_custom]
                                data-dashboard-custom-date="true"
                                class="input input-bordered input-sm w-full";
                        }
                    }
                    label class="form-control" {
                        span class="text-xs font-medium cc-muted" { "Net worth chart" }
                        select name="net_worth_view" class="select select-bordered select-sm w-full" {
                            @for (val, lbl) in NET_WORTH_VIEWS {
                                option value=(val) selected[f.net_worth_view == *val] { (lbl) }
                            }
                        }
                    }
                    (checklist_filter(
                        "Expense accounts",
                        "expense_account_id",
                        &exp_items,
                        &exp_set,
                        "dashboard-expense-account-select",
                        "",
                        "None",
                        "All",
                    ))
                    (checklist_filter(
                        "Categories",
                        "category_id",
                        &cat_items,
                        &cat_set,
                        "dashboard-category-select",
                        "",
                        "All",
                        "All",
                    ))
                    (checklist_filter(
                        "Net worth accounts",
                        "net_worth_account_id",
                        &nw_items,
                        &nw_set,
                        "dashboard-net-worth-account-select",
                        "",
                        "None",
                        "All",
                    ))
                }
                div class="cc-dashboard-filter-actions" {
                    input type="hidden" name="expense_account_filter" value="1";
                    input type="hidden" name="net_worth_account_filter" value="1";
                    a
                        href="/finance/dashboard"
                        hx-get="/finance/dashboard"
                        hx-target="#dashboard-content"
                        hx-swap="outerHTML"
                        hx-push-url="true"
                        class="btn btn-sm btn-ghost"
                    {
                        "Reset"
                    }
                    button type="submit" class="btn btn-sm btn-primary" { "Apply" }
                }
            }
        }
    }
}

pub fn dashboard_page(data: &DashboardViewModel) -> Markup {
    html! {
        div id="dashboard-content" class="cc-dashboard flex min-w-0 max-w-full flex-col gap-8" {
            header class="space-y-3" {
                div class="flex flex-wrap items-center justify-between gap-3" {
                    h1 class="cc-page-title text-4xl font-semibold text-base-content" { "Dashboard" }
                    div class="flex flex-wrap items-center gap-2" {
                        div
                            data-testid="dashboard-quick-presets"
                            role="group"
                            aria-label="Date range presets"
                            class="join"
                        {
                            @for preset in &data.quick_presets {
                                @let btn_cls = if preset.active {
                                    "btn btn-sm join-item btn-primary"
                                } else {
                                    "btn btn-sm join-item btn-ghost border border-base-300/70"
                                };
                                a
                                    href=(preset.href)
                                    hx-get=(preset.href)
                                    hx-target="#dashboard-content"
                                    hx-swap="outerHTML"
                                    hx-push-url="true"
                                    data-dashboard-quick-preset=(preset.value)
                                    class=(btn_cls)
                                {
                                    (preset.label)
                                }
                            }
                        }
                        button
                            type="button"
                            data-testid="dashboard-filter-trigger"
                            onclick="document.getElementById('dashboard-filter-overlay')?.classList.add('cc-open')"
                            class="btn btn-sm btn-outline gap-1.5"
                        {
                            span { "Filters" }
                            @if data.active_filter_count > 0 {
                                span class="badge badge-primary badge-xs" { (data.active_filter_count) }
                            }
                        }
                    }
                }
                @if !data.active_filter_chips.is_empty() || data.has_non_default_filters {
                    div data-testid="dashboard-active-filters" class="flex flex-wrap items-center gap-2 text-xs" {
                        @for chip in &data.active_filter_chips {
                            span class="badge badge-ghost badge-sm border border-base-300/70 px-2.5 py-2.5" {
                                (chip)
                            }
                        }
                        @if data.has_non_default_filters {
                            a
                                href="/finance/dashboard"
                                hx-get="/finance/dashboard"
                                hx-target="#dashboard-content"
                                hx-swap="outerHTML"
                                hx-push-url="true"
                                data-testid="dashboard-reset-filters"
                                class="btn btn-xs btn-ghost cc-muted hover:text-base-content"
                            {
                                "Reset"
                            }
                        }
                    }
                }
                (dashboard_filters(data))
            }
            section data-testid="summary-stats" class="grid grid-cols-2 md:grid-cols-4 gap-4" {
                div data-testid="stat-this-month" class="cc-glass rounded-xl p-4 space-y-1" {
                    p class="text-xs uppercase tracking-wider cc-subtle" { "This Month" }
                    p class="text-2xl font-semibold tabular-nums text-base-content" { (data.this_month_expenses) }
                    p class="text-xs tabular-nums cc-muted" { (data.this_month_expenses_projection) }
                }
                div data-testid="stat-selected-expenses" class="cc-glass rounded-xl p-4 space-y-1" {
                    p class="text-xs uppercase tracking-wider cc-subtle" { "Selected Expenses" }
                    p class="text-2xl font-semibold tabular-nums text-base-content" { (data.selected_expenses) }
                    p class="text-xs cc-muted" { (data.selected_expenses_subtitle) }
                }
                div class="cc-glass rounded-xl p-4 space-y-1" {
                    p class="text-xs uppercase tracking-wider cc-subtle" { "Monthly Avg" }
                    p class="text-2xl font-semibold tabular-nums text-base-content" { (data.avg_monthly_expenses) }
                    p class="text-xs tabular-nums cc-muted" { (data.avg_monthly_expenses_projection) }
                }
                div data-testid="stat-net-worth" class="cc-glass rounded-xl p-4 space-y-1" {
                    p class="text-xs uppercase tracking-wider cc-subtle" { "Net Worth" }
                    p class="text-2xl font-semibold tabular-nums text-base-content" { (data.current_net_worth) }
                    @if !data.net_worth_mom_subtitle.is_empty() {
                        p class=(format!("text-xs tabular-nums {}", delta_text_cls(data.net_worth_mom_positive))) {
                            (data.net_worth_mom_subtitle)
                        }
                    }
                }
            }
            section data-testid="expenses-section" class="min-w-0 space-y-4" {
                div class="flex items-baseline justify-between gap-2" {
                    h2 class="text-xl font-semibold text-base-content" { "Expenses" }
                    span class="text-xs cc-muted" { (data.filters.range_label) }
                }
                @if !data.expense_bars.is_empty() {
                    div class="cc-chart-card cc-glass min-w-0 rounded-xl p-4" {
                        script type="application/json" data-cc-chart-tooltips="expense" {
                            (PreEscaped(&data.expense_tooltips_json))
                        }
                        div data-testid="expense-chart-scroll" class="cc-chart-scroll" {
                            div style=(data.expense_chart_width_style) class="cc-chart-canvas" {
                                div class="relative" {
                                    (y_axis_grid(&data.expense_y_ticks, "h-44"))
                                    (year_marker_overlay(&data.expense_year_markers, "expense-year-markers", "h-44"))
                                    div class="relative z-10 flex items-end gap-1 h-44" {
                                        @for (idx, bar) in data.expense_bars.iter().enumerate() {
                                            div
                                                tabindex="0"
                                                aria-label=(format!("{} expenses {}", bar.month, bar.amt_fmt))
                                                data-expense-total=(bar.amt_fmt)
                                                data-cc-stacked-bar="true"
                                                data-cc-tooltip-chart="expense"
                                                data-cc-tooltip-index=(idx)
                                                class="group flex-1 flex flex-col items-end justify-end relative h-full focus:outline-none"
                                            {
                                                span
                                                    title=(bar.amt_fmt)
                                                    style=(bar.total_position_style)
                                                    data-bar-total-label=(bar.total_compact)
                                                    class="pointer-events-none absolute left-0 z-20 mb-1 w-full truncate text-center text-[9px] font-medium leading-none tabular-nums text-base-content/70"
                                                {
                                                    (bar.total_compact)
                                                }
                                                div class="flex h-full w-full flex-col-reverse justify-start overflow-hidden rounded-t" {
                                                    @for seg in &bar.segments {
                                                        div
                                                            style=(format!("{}; background:{}", seg.height_style, seg.color))
                                                            aria-label=(format!("{} {} {}", bar.month, seg.label, seg.value_fmt))
                                                            data-expense-segment-label=(seg.label)
                                                            data-expense-segment-value=(seg.value_fmt)
                                                            class="w-full opacity-85 transition-opacity group-hover:opacity-100 group-focus-within:opacity-100"
                                                        {}
                                                    }
                                                }
                                            }
                                        }
                                    }
                                    (expense_trailing_average_overlay(data))
                                    (y_axis_labels(&data.expense_y_ticks, "h-44"))
                                }
                                div class="flex gap-1 mt-1" {
                                    @for m in &data.expense_months {
                                        div class="flex-1 truncate text-center text-xs cc-subtle" { (m) }
                                    }
                                }
                            }
                        }
                        div class="mt-3 flex flex-wrap items-center gap-3" {
                            @for item in &data.expense_chart_legend {
                                div class="flex items-center gap-2" {
                                    span class="inline-block h-2 w-4 rounded" style=(format!("background:{}", item.color)) {}
                                    span class="text-xs cc-muted" { (item.label) }
                                }
                            }
                            div class="flex items-center gap-2" {
                                span class="inline-block h-0.5 w-6 rounded bg-warning" {}
                                span class="text-xs cc-muted" { "12-month avg" }
                            }
                        }
                    }
                } @else {
                    p class="text-sm cc-muted" {
                        "No expense data yet. Add some transactions to see your spending trends."
                    }
                }
                @if !data.cat_month_rows.is_empty() {
                    div data-testid="expense-category-table" class="cc-glass cc-matrix-scroll rounded-xl" {
                        table class="table table-sm cc-matrix-table text-sm" {
                            thead {
                                tr {
                                    th class="cc-col-sticky-left px-4 py-2.5 text-left font-medium cc-muted" { "Category" }
                                    @for m in &data.cat_months {
                                        th class="px-3 py-2.5 text-right font-medium cc-muted" { (m) }
                                    }
                                    th class="px-3 py-2.5 text-right font-medium cc-muted" { "Avg/mo" }
                                    th class="cc-col-sticky-right px-4 py-2.5 text-right font-medium text-base-content" { "Total" }
                                }
                            }
                            tbody {
                                @for row in &data.cat_month_rows {
                                    tr {
                                        td title=(row.category) class="cc-col-sticky-left px-4 py-2 font-medium text-base-content" {
                                            a
                                                href=(row.drilldown_href)
                                                data-testid="category-drilldown-link"
                                                class="hover:text-primary hover:underline"
                                            {
                                                (row.category)
                                            }
                                        }
                                        @for t in &row.totals {
                                            td class="px-3 py-2 text-right cc-muted" { (t) }
                                        }
                                        td class="px-3 py-2 text-right cc-muted" { (row.avg) }
                                        td class="cc-col-sticky-right px-4 py-2 text-right font-medium text-base-content" { (row.total) }
                                    }
                                }
                            }
                            tfoot {
                                tr data-testid="expense-category-total-row" {
                                    td class="cc-col-sticky-left px-4 py-2.5 text-left text-base-content" { "Total" }
                                    @for t in &data.cat_footer_totals {
                                        td class="px-3 py-2.5 text-right text-base-content" { (t) }
                                    }
                                    td class="px-3 py-2.5 text-right text-base-content" { (data.cat_footer_avg) }
                                    td class="cc-col-sticky-right px-4 py-2.5 text-right text-base-content" { (data.cat_footer_total) }
                                }
                            }
                        }
                    }
                }
            }
            section data-testid="net-worth-section" class="min-w-0 space-y-4" {
                div class="flex items-baseline justify-between gap-2" {
                    h2 class="text-xl font-semibold text-base-content" { "Net Worth" }
                    span class="text-xs cc-muted" { (data.filters.range_label) }
                }
                @if !data.nw_chart_bars.is_empty() {
                    div data-testid="net-worth-chart" class="cc-chart-card cc-glass min-w-0 rounded-xl p-4" {
                        script type="application/json" data-cc-chart-tooltips="net-worth" {
                            (PreEscaped(&data.nw_tooltips_json))
                        }
                        div data-testid="net-worth-chart-scroll" class="cc-chart-scroll" {
                            div style=(data.nw_chart_width_style) class="cc-chart-canvas" {
                                div class="relative" {
                                    (y_axis_grid(&data.nw_y_ticks, "h-48"))
                                    (year_marker_overlay(&data.nw_year_markers, "net-worth-year-markers", "h-48"))
                                    div class="relative z-10 flex items-end gap-1 h-48" {
                                        @for (idx, bar) in data.nw_chart_bars.iter().enumerate() {
                                            div
                                                data-nw-total=(bar.total_fmt)
                                                data-cc-stacked-bar="true"
                                                data-cc-tooltip-chart="net-worth"
                                                data-cc-tooltip-index=(idx)
                                                tabindex="0"
                                                aria-label=(format!("{} total net worth {}", bar.month, bar.total_fmt))
                                                class="group relative flex-1 flex flex-col items-end justify-end h-48 min-w-6 focus:outline-none"
                                            {
                                                span
                                                    title=(bar.total_fmt)
                                                    style=(bar.total_position_style)
                                                    data-bar-total-label=(bar.total_compact)
                                                    class="pointer-events-none absolute left-0 z-20 mb-1 w-full truncate text-center text-[9px] font-medium leading-none tabular-nums text-base-content/70"
                                                {
                                                    (bar.total_compact)
                                                }
                                                div class="flex h-full w-full flex-col-reverse justify-start overflow-hidden rounded-t" {
                                                    @for seg in &bar.segments {
                                                        div
                                                            style=(format!("{}; background:{}", seg.height_style, seg.color))
                                                            aria-label=(format!("{} {} {}", bar.month, seg.label, seg.value_fmt))
                                                            data-nw-segment-label=(seg.label)
                                                            data-nw-segment-value=(seg.value_fmt)
                                                            class="relative w-full opacity-85 transition-opacity group-hover:opacity-100 group-focus-within:opacity-100"
                                                        {}
                                                    }
                                                }
                                            }
                                        }
                                    }
                                    (net_worth_trailing_average_overlay(data))
                                    (y_axis_labels(&data.nw_y_ticks, "h-48"))
                                }
                                div class="flex gap-1 mt-1" {
                                    @for bar in &data.nw_chart_bars {
                                        div class="flex-1 truncate text-center text-xs cc-subtle" { (bar.month) }
                                    }
                                }
                            }
                        }
                        div class="flex flex-wrap gap-4 mt-3" {
                            @for item in &data.nw_chart_legend {
                                div class="flex items-center gap-1.5" {
                                    span class="inline-block h-2 w-4 rounded" style=(format!("background:{}", item.color)) {}
                                    span class="text-xs cc-muted" { (item.label) }
                                }
                            }
                            @if !data.nw_trailing_avg_points.is_empty() {
                                div class="flex items-center gap-1.5" {
                                    span class="inline-block h-0.5 w-6 rounded bg-warning" {}
                                    span class="text-xs cc-muted" { "12-month avg" }
                                }
                            }
                        }
                    }
                }
                @if !data.nw_table_rows.is_empty() {
                    div data-testid="net-worth-table" class="cc-glass cc-matrix-scroll rounded-xl" {
                        table class="table table-sm cc-matrix-table text-sm" {
                            thead {
                                tr {
                                    th class="cc-col-sticky-left px-4 py-2.5 text-left font-medium cc-muted" { "Account" }
                                    @for m in &data.nw_table_months {
                                        th class="px-3 py-2.5 text-right font-medium cc-muted" { (m) }
                                    }
                                    th class="cc-col-sticky-right px-4 py-2.5 text-right font-medium text-base-content" { "MoM Δ" }
                                }
                            }
                            tbody {
                                @for row in &data.nw_table_rows {
                                    tr {
                                        td title=(row.label) class="cc-col-sticky-left px-4 py-2 font-medium text-base-content" { (row.label) }
                                        @for bal in &row.balances {
                                            td class="px-3 py-2 text-right cc-muted" { (bal) }
                                        }
                                        td class=(format!("cc-col-sticky-right px-4 py-2 text-right font-medium {}", delta_text_cls(row.mom_positive))) {
                                            (row.mom_delta)
                                        }
                                    }
                                }
                            }
                            tfoot {
                                tr data-testid="net-worth-total-row" {
                                    td class="cc-col-sticky-left px-4 py-2.5 text-left text-base-content" { "Total Net Worth" }
                                    @for bal in &data.nw_footer_balances {
                                        td class="px-3 py-2.5 text-right text-base-content" { (bal) }
                                    }
                                    td class=(format!("cc-col-sticky-right px-4 py-2.5 text-right {}", delta_text_cls(data.nw_footer_mom_positive))) {
                                        (data.nw_footer_mom_delta)
                                    }
                                }
                            }
                        }
                    }
                } @else {
                    p class="text-sm cc-muted" {
                        "No net worth data yet. Import account balances or add net worth transactions."
                    }
                }
            }
        }
    }
}
