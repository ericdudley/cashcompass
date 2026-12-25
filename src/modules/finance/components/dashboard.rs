use std::collections::HashSet;

use maud::{html, Markup, PreEscaped};

use crate::modules::finance::components::filter_controls::{checklist_filter, ChecklistItem};
use crate::modules::finance::services::dashboard::{
    ChartSegment, DashboardViewModel, YearMarker, DATE_PRESETS, NET_WORTH_VIEWS,
};

const DASHBOARD_FILTER_SCRIPT: &str = r#"
(() => {
  const overlay = document.getElementById('dashboard-filter-overlay');
  if (!overlay) return;
  const preset = overlay.querySelector('[data-dashboard-date-preset]');
  const dateFields = overlay.querySelector('[data-dashboard-date-fields]');
  const dates = overlay.querySelectorAll('[data-dashboard-custom-date]');
  const syncDates = () => {
    const isCustom = preset?.value === 'custom';
    dateFields?.classList.toggle('hidden', !isCustom);
    dates.forEach((input) => { input.disabled = !isCustom; });
  };
  overlay.addEventListener('click', (event) => {
    if (event.target === overlay || event.target.classList.contains('cc-dashboard-filter-backdrop')) {
      overlay.classList.remove('cc-open');
    }
  });
  preset?.addEventListener('change', syncDates);
  dates.forEach((input) => {
    input.addEventListener('input', () => {
      if (preset && preset.value !== 'custom') {
        preset.value = 'custom';
        syncDates();
      }
    });
  });
  syncDates();
})();
"#;

const STACKED_BAR_TOOLTIP_SCRIPT: &str = r#"
(() => {
  let floatingTooltip = null;

  const hideTooltip = () => {
    floatingTooltip?.remove();
    floatingTooltip = null;
  };

  const showTooltip = (bar) => {
    const source = bar.querySelector('[data-cc-stacked-tooltip]');
    if (!source) return;

    hideTooltip();
    floatingTooltip = source.cloneNode(true);
    floatingTooltip.hidden = false;
    floatingTooltip.removeAttribute('data-cc-stacked-tooltip');
    floatingTooltip.setAttribute('data-cc-floating-tooltip', 'true');
    Object.assign(floatingTooltip.style, {
      position: 'fixed',
      zIndex: '120',
      display: 'block',
      minWidth: '12rem',
      maxWidth: 'min(16rem, calc(100vw - 1rem))',
      maxHeight: 'calc(100vh - 1rem)',
      overflowY: 'auto',
      pointerEvents: 'none',
    });
    document.body.appendChild(floatingTooltip);

    const gap = 8;
    const edge = 8;
    const barRect = bar.getBoundingClientRect();
    const tooltipRect = floatingTooltip.getBoundingClientRect();
    const maxLeft = Math.max(edge, window.innerWidth - tooltipRect.width - edge);
    const left = Math.min(
      Math.max(barRect.left + barRect.width / 2 - tooltipRect.width / 2, edge),
      maxLeft,
    );

    let top = barRect.top - tooltipRect.height - gap;
    if (top < edge) top = barRect.bottom + gap;
    top = Math.min(
      Math.max(top, edge),
      Math.max(edge, window.innerHeight - tooltipRect.height - edge),
    );

    floatingTooltip.style.left = `${left}px`;
    floatingTooltip.style.top = `${top}px`;
  };

  document.querySelectorAll('[data-cc-stacked-bar]').forEach((bar) => {
    bar.addEventListener('mouseenter', () => showTooltip(bar));
    bar.addEventListener('mouseleave', hideTooltip);
    bar.addEventListener('focusin', () => showTooltip(bar));
    bar.addEventListener('focusout', () => {
      requestAnimationFrame(() => {
        if (!bar.contains(document.activeElement)) hideTooltip();
      });
    });
  });

  window.addEventListener('resize', hideTooltip);
  document.addEventListener('scroll', hideTooltip, true);
})();
"#;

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

fn stacked_bar_tooltip(
    month: &str,
    total: &str,
    segments: &[ChartSegment],
    testid: &str,
) -> Markup {
    html! {
        div
            aria-hidden="true"
            data-testid=(testid)
            data-cc-stacked-tooltip="true"
            hidden
            class="cc-stacked-bar-tooltip rounded bg-base-300 px-3 py-2 text-xs text-base-content shadow-lg"
        {
            div class="mb-1 border-b border-base-300/70 pb-1 text-xs font-semibold text-base-content" {
                (month)
            }
            div data-stacked-bar-label="Total" class="mb-1 grid grid-cols-[minmax(0,1fr)_auto] items-center gap-x-5" {
                span class="cc-muted" { "Total" }
                span class="whitespace-nowrap text-right font-semibold tabular-nums text-base-content" { (total) }
            }
            @for seg in segments {
                div data-stacked-bar-label=(seg.label) class="grid grid-cols-[minmax(0,1fr)_auto] items-center gap-x-5" {
                    span title=(seg.label) class="min-w-0 truncate cc-muted" { (seg.label) }
                    span class="whitespace-nowrap text-right font-medium tabular-nums text-base-content" { (seg.value_fmt) }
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
        div data-testid="expense-trailing-average-points" class="absolute inset-0 h-36 w-full text-warning pointer-events-none z-20" {
            (trailing_avg_svg(
                &data.expense_trailing_avg_points,
                "expense-trailing-average",
                "expense-trailing-average-line",
                "h-36",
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
        div data-testid="net-worth-trailing-average-points" class="absolute inset-0 h-40 w-full text-warning pointer-events-none z-20" {
            (trailing_avg_svg(
                &data.nw_trailing_avg_points,
                "net-worth-trailing-average",
                "net-worth-trailing-average-line",
                "h-40",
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
                    a href="/finance/dashboard" class="btn btn-sm btn-ghost" { "Reset" }
                    button type="submit" class="btn btn-sm btn-primary" { "Apply" }
                }
            }
            script { (PreEscaped(DASHBOARD_FILTER_SCRIPT)) }
        }
    }
}

pub fn dashboard_page(data: &DashboardViewModel) -> Markup {
    html! {
        div class="cc-dashboard flex min-w-0 max-w-full flex-col gap-10" {
            header class="space-y-2" {
                div class="flex items-center justify-between gap-4" {
                    h1 class="cc-page-title text-4xl font-semibold text-base-content" { "Dashboard" }
                    button
                        type="button"
                        data-testid="dashboard-filter-trigger"
                        onclick="document.getElementById('dashboard-filter-overlay')?.classList.add('cc-open')"
                        class="btn btn-sm btn-primary"
                    {
                        "Filters"
                    }
                }
                (dashboard_filters(data))
            }
            section data-testid="summary-stats" class="grid grid-cols-2 md:grid-cols-4 gap-4" {
                div data-testid="stat-this-month" class="cc-glass rounded-xl p-4 space-y-1" {
                    p class="text-xs uppercase tracking-wider cc-subtle" { "This Month" }
                    p class="text-2xl font-semibold text-base-content" { (data.this_month_expenses) }
                    p class="text-xs cc-muted" { (data.this_month_expenses_projection) }
                }
                div data-testid="stat-selected-expenses" class="cc-glass rounded-xl p-4 space-y-1" {
                    p class="text-xs uppercase tracking-wider cc-subtle" { "Selected Expenses" }
                    p class="text-2xl font-semibold text-base-content" { (data.selected_expenses) }
                    p class="text-xs cc-muted" { (data.selected_expenses_projection) }
                }
                div class="cc-glass rounded-xl p-4 space-y-1" {
                    p class="text-xs uppercase tracking-wider cc-subtle" { "Monthly Avg" }
                    p class="text-2xl font-semibold text-base-content" { (data.avg_monthly_expenses) }
                    p class="text-xs cc-muted" { (data.avg_monthly_expenses_projection) }
                }
                div class="cc-glass rounded-xl p-4 space-y-1" {
                    p class="text-xs uppercase tracking-wider cc-subtle" { "Net Worth" }
                    p class="text-2xl font-semibold text-base-content" { (data.current_net_worth) }
                }
            }
            section data-testid="expenses-section" class="min-w-0 space-y-4" {
                h2 class="text-xl font-semibold text-base-content" { "Expenses" }
                @if !data.expense_bars.is_empty() {
                    div class="cc-chart-card cc-glass min-w-0 rounded-xl p-4" {
                        div data-testid="expense-chart-scroll" class="cc-chart-scroll" {
                            div style=(data.expense_chart_width_style) class="cc-chart-canvas" {
                                div class="relative" {
                                    (year_marker_overlay(&data.expense_year_markers, "expense-year-markers", "h-36"))
                                    div class="relative z-10 flex items-end gap-1 h-36" {
                                        @for bar in &data.expense_bars {
                                            div
                                                tabindex="0"
                                                aria-label=(format!("{} expenses {}", bar.month, bar.amt_fmt))
                                                data-expense-total=(bar.amt_fmt)
                                                data-cc-stacked-bar="true"
                                                class="group flex-1 flex flex-col items-end justify-end relative h-full focus:outline-none"
                                            {
                                                (stacked_bar_tooltip(&bar.month, &bar.amt_fmt, &bar.segments, "expense-month-tooltip"))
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
                                    span class="inline-block h-2 w-5 rounded" style=(format!("background:{}", item.color)) {}
                                    span class="text-xs cc-muted" { (item.label) }
                                }
                            }
                            span class="inline-block h-0.5 w-6 rounded bg-warning" {}
                            span class="text-xs cc-muted" { "12-month avg" }
                        }
                    }
                } @else {
                    p class="text-sm cc-muted" {
                        "No expense data yet. Add some transactions to see your spending trends."
                    }
                }
                @if !data.cat_month_rows.is_empty() {
                    div class="cc-glass overflow-x-auto rounded-xl" {
                        table class="table w-full text-sm" {
                            thead {
                                tr class="border-b border-base-300" {
                                    th class="px-4 py-2 text-left font-medium cc-muted" { "Category" }
                                    @for m in &data.cat_months {
                                        th class="px-3 py-2 text-right font-medium cc-muted" { (m) }
                                    }
                                    th class="px-4 py-2 text-right font-medium cc-muted" { "Total" }
                                }
                            }
                            tbody {
                                @for row in &data.cat_month_rows {
                                    tr class="border-b border-base-300/70 hover:bg-base-200/60" {
                                        td class="px-4 py-2 text-base-content" { (row.category) }
                                        @for t in &row.totals {
                                            td class="px-3 py-2 text-right cc-muted" { (t) }
                                        }
                                        td class="px-4 py-2 text-right font-medium text-base-content" { (row.total) }
                                    }
                                }
                            }
                        }
                    }
                }
            }
            section data-testid="net-worth-section" class="min-w-0 space-y-4" {
                h2 class="text-xl font-semibold text-base-content" { "Net Worth" }
                @if !data.nw_chart_bars.is_empty() {
                    div data-testid="net-worth-chart" class="cc-chart-card cc-glass min-w-0 rounded-xl p-4" {
                        div data-testid="net-worth-chart-scroll" class="cc-chart-scroll" {
                            div style=(data.nw_chart_width_style) class="cc-chart-canvas" {
                                div class="relative" {
                                    (year_marker_overlay(&data.nw_year_markers, "net-worth-year-markers", "h-40"))
                                    div class="relative z-10 flex items-end gap-1 h-40" {
                                        @for bar in &data.nw_chart_bars {
                                            div
                                                data-nw-total=(bar.total_fmt)
                                                data-cc-stacked-bar="true"
                                                tabindex="0"
                                                aria-label=(format!("{} total net worth {}", bar.month, bar.total_fmt))
                                                class="group relative flex-1 flex flex-col items-end justify-end h-40 min-w-6 focus:outline-none"
                                            {
                                                (stacked_bar_tooltip(&bar.month, &bar.total_fmt, &bar.segments, "net-worth-month-tooltip"))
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
                                }
                                div class="flex gap-1 mt-1" {
                                    @for bar in &data.nw_chart_bars {
                                        div class="flex-1 truncate text-center text-xs cc-subtle" { (bar.month) }
                                    }
                                }
                            }
                        }
                        div class="flex flex-wrap gap-4 mt-2" {
                            @for item in &data.nw_chart_legend {
                                div class="flex items-center gap-1.5" {
                                    span class="inline-block h-2 w-5 rounded" style=(format!("background:{}", item.color)) {}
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
                    div data-testid="net-worth-table" class="cc-glass overflow-x-auto rounded-xl" {
                        table class="table w-full text-sm" {
                            thead {
                                tr class="border-b border-base-300" {
                                    th class="px-4 py-2 text-left font-medium cc-muted" { "Account" }
                                    @for m in &data.nw_months {
                                        th class="px-3 py-2 text-right font-medium cc-muted" { (m) }
                                    }
                                }
                            }
                            tbody {
                                @for row in &data.nw_table_rows {
                                    tr class="border-b border-base-300/70 hover:bg-base-200/60" {
                                        td class="px-4 py-2 text-base-content" { (row.label) }
                                        @for bal in &row.balances {
                                            td class="px-3 py-2 text-right cc-muted" { (bal) }
                                        }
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
            script { (PreEscaped(STACKED_BAR_TOOLTIP_SCRIPT)) }
        }
    }
}
