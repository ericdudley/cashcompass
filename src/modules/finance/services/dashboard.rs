use std::collections::{BTreeSet, HashMap, HashSet};

use jiff::civil::Date;
use rusqlite::Connection;
use serde::Serialize;

use crate::modules::finance::format::{cents_abs, cents_dollars};
use crate::modules::finance::models::{
    Account, AccountMonthBalance, Category, ExpenseMonthCategoryTotal, TransactionFilter,
};
use crate::modules::finance::services::transaction::TransactionService;
use crate::platform::dates::last_day_of_month;
use crate::platform::error::AppError;
use crate::platform::forms::{pair_get, pair_get_all, pair_has};

pub const DEFAULT_DATE_PRESET: &str = "last_year_and_ytd";

pub const DATE_PRESETS: &[(&str, &str)] = &[
    ("last_year_and_ytd", "Last year + YTD"),
    ("this_year", "This year"),
    ("last_6_months", "Last 6 months"),
    ("last_3_months", "Last 3 months"),
    ("this_month", "This month"),
    ("last_month", "Last month"),
    ("all_time", "All time"),
    ("custom", "Custom"),
];

pub const QUICK_DATE_PRESETS: &[(&str, &str)] = &[
    ("last_3_months", "3M"),
    ("last_6_months", "6M"),
    ("this_year", "YTD"),
    ("last_year_and_ytd", "1Y+YTD"),
    ("all_time", "All"),
];

pub const NET_WORTH_VIEWS: &[(&str, &str)] = &[
    ("total_accounts", "Total + accounts"),
    ("total_only", "Total only"),
    ("accounts_only", "Accounts only"),
];

pub const NW_COLORS: &[&str] = &[
    "#34d399", "#60a5fa", "#f472b6", "#fbbf24", "#a78bfa", "#fb923c", "#2dd4bf", "#f87171",
    "#818cf8", "#a3e635", "#38bdf8", "#e879f9", "#facc15", "#4ade80",
];

pub const EXPENSE_COLORS: &[&str] = &[
    "#34d399", "#60a5fa", "#f472b6", "#fbbf24", "#a78bfa", "#fb923c", "#2dd4bf", "#f87171",
    "#818cf8", "#a3e635", "#38bdf8", "#e879f9", "#facc15", "#4ade80",
];

pub const TOTAL_NW_COLOR: &str = "#f8fafc";

#[derive(Clone, Debug)]
pub struct DashboardFilters {
    pub date_preset: String,
    pub date_from: String,
    pub date_to: String,
    pub date_from_display: String,
    pub date_to_display: String,
    pub category_ids: Vec<i64>,
    pub expense_account_ids: Vec<i64>,
    pub net_worth_account_ids: Vec<i64>,
    pub expense_accounts_submitted: bool,
    pub net_worth_accounts_submitted: bool,
    pub net_worth_view: String,
    pub range_label: String,
}

#[derive(Clone, Debug)]
pub struct QuickPresetLink {
    pub value: String,
    pub label: String,
    pub href: String,
    pub active: bool,
}

#[derive(Clone, Debug)]
pub struct ChartSegment {
    pub label: String,
    pub value_fmt: String,
    pub height_style: String,
    pub color: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct TooltipSegment {
    pub label: String,
    pub value: String,
    pub color: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct ChartTooltipPayload {
    pub month: String,
    pub total: String,
    pub segments: Vec<TooltipSegment>,
}

#[derive(Clone, Debug)]
pub struct YAxisTick {
    pub label: String,
    pub bottom_style: String,
}

#[derive(Clone, Debug)]
pub struct ExpenseBar {
    pub month: String,
    pub amt_fmt: String,
    pub total_compact: String,
    pub total_position_style: String,
    pub trailing_avg_fmt: String,
    pub segments: Vec<ChartSegment>,
}

#[derive(Clone, Debug)]
pub struct NetWorthBar {
    pub month: String,
    pub total_fmt: String,
    pub total_compact: String,
    pub total_position_style: String,
    pub segments: Vec<ChartSegment>,
}

#[derive(Clone, Debug)]
pub struct LegendItem {
    pub label: String,
    pub color: String,
}

#[derive(Clone, Debug)]
pub struct YearMarker {
    pub year: String,
    pub left_style: String,
    pub value: String,
    pub value_label: String,
}

#[derive(Clone, Debug)]
pub struct CategoryMonthRow {
    pub category: String,
    pub drilldown_href: String,
    pub totals: Vec<String>,
    pub total: String,
    pub avg: String,
}

#[derive(Clone, Debug)]
pub struct NetWorthTableRow {
    pub label: String,
    pub balances: Vec<String>,
    pub mom_delta: String,
    pub mom_positive: Option<bool>,
}

#[derive(Clone, Debug)]
pub struct DashboardViewModel {
    pub filters: DashboardFilters,
    pub quick_presets: Vec<QuickPresetLink>,
    pub active_filter_chips: Vec<String>,
    pub active_filter_count: usize,
    pub has_non_default_filters: bool,
    pub categories: Vec<Category>,
    pub expense_accounts: Vec<Account>,
    pub net_worth_accounts: Vec<Account>,
    pub this_month_expenses: String,
    pub this_month_expenses_projection: String,
    pub selected_expenses: String,
    pub selected_expenses_subtitle: String,
    pub avg_monthly_expenses: String,
    pub avg_monthly_expenses_projection: String,
    pub current_net_worth: String,
    pub net_worth_mom_subtitle: String,
    pub net_worth_mom_positive: Option<bool>,
    pub expense_bars: Vec<ExpenseBar>,
    pub expense_tooltips_json: String,
    pub expense_y_ticks: Vec<YAxisTick>,
    pub expense_chart_legend: Vec<LegendItem>,
    pub expense_chart_width_style: String,
    pub expense_trailing_avg_points: String,
    pub expense_year_markers: Vec<YearMarker>,
    pub expense_months: Vec<String>,
    pub cat_months: Vec<String>,
    pub cat_month_rows: Vec<CategoryMonthRow>,
    pub cat_footer_totals: Vec<String>,
    pub cat_footer_total: String,
    pub cat_footer_avg: String,
    pub nw_months: Vec<String>,
    pub nw_table_months: Vec<String>,
    pub nw_chart_width_style: String,
    pub nw_y_ticks: Vec<YAxisTick>,
    pub nw_year_markers: Vec<YearMarker>,
    pub nw_chart_bars: Vec<NetWorthBar>,
    pub nw_tooltips_json: String,
    pub nw_chart_legend: Vec<LegendItem>,
    pub nw_trailing_avg_points: String,
    pub nw_trailing_avg_values: Vec<String>,
    pub nw_table_rows: Vec<NetWorthTableRow>,
    pub nw_footer_balances: Vec<String>,
    pub nw_footer_mom_delta: String,
    pub nw_footer_mom_positive: Option<bool>,
}

pub struct DashboardMetricsService;

impl DashboardMetricsService {
    pub fn build(
        conn: &Connection,
        raw_params: &[(String, String)],
        accounts: &[Account],
        categories: &[Category],
        today: Date,
    ) -> Result<DashboardViewModel, AppError> {
        let filters = parse_dashboard_filters(raw_params, accounts, categories, today);

        let (expense_buckets, this_month_expenses) = if filters.expense_account_ids.is_empty() {
            (Vec::new(), 0)
        } else {
            let lookback_from = shift_date_months_back(&filters.date_from, 11);
            let selected = TransactionService::expense_monthly_by_category(
                conn,
                &TransactionFilter {
                    date_from: lookback_from.clone(),
                    date_to: filters.date_to.clone(),
                    account_ids: filters.expense_account_ids.clone(),
                    category_ids: filters.category_ids.clone(),
                    account_type: "expenses".to_string(),
                    ..Default::default()
                },
            )?;
            let (cm_from, cm_to) = current_month_date_range(today);
            let current_month_covered = (lookback_from.is_empty() || lookback_from <= cm_from)
                && (filters.date_to.is_empty() || filters.date_to >= cm_to);
            let current_month_total = if current_month_covered {
                let current_ym = format!("{:04}-{:02}", today.year(), today.month());
                selected
                    .iter()
                    .filter(|b| b.month == current_ym)
                    .map(|b| b.total_cents)
                    .sum()
            } else {
                TransactionService::expense_sum(
                    conn,
                    &TransactionFilter {
                        date_from: cm_from,
                        date_to: cm_to,
                        account_ids: filters.expense_account_ids.clone(),
                        category_ids: filters.category_ids.clone(),
                        account_type: "expenses".to_string(),
                        ..Default::default()
                    },
                )?
            };
            (selected, current_month_total)
        };

        let balances =
            if filters.net_worth_accounts_submitted && filters.net_worth_account_ids.is_empty() {
                Vec::new()
            } else {
                TransactionService::balances_by_month(conn, &filters.net_worth_account_ids)?
            };

        Ok(build_dashboard_view_model(
            filters,
            accounts,
            categories,
            &expense_buckets,
            this_month_expenses,
            &balances,
        ))
    }
}

pub fn parse_dashboard_filters(
    raw_params: &[(String, String)],
    accounts: &[Account],
    categories: &[Category],
    today: Date,
) -> DashboardFilters {
    let raw_preset = pair_get(raw_params, "date_preset").unwrap_or(DEFAULT_DATE_PRESET);
    let preset = if DATE_PRESETS.iter().any(|(v, _)| *v == raw_preset) {
        raw_preset.to_string()
    } else {
        DEFAULT_DATE_PRESET.to_string()
    };

    let mut date_from_display = normalize_iso_date(pair_get(raw_params, "date_from").unwrap_or(""));
    let mut date_to_display = normalize_iso_date(pair_get(raw_params, "date_to").unwrap_or(""));
    let (mut date_from, mut date_to);

    if preset == "custom" {
        date_from = date_from_display.replace('-', "_");
        date_to = date_to_display.replace('-', "_");
        if !date_from.is_empty() && !date_to.is_empty() && date_from > date_to {
            std::mem::swap(&mut date_from, &mut date_to);
            std::mem::swap(&mut date_from_display, &mut date_to_display);
        }
    } else {
        let (df, dt) = preset_dates(&preset, today);
        date_from = df;
        date_to = dt;
        date_from_display = date_from.replace('_', "-");
        date_to_display = date_to.replace('_', "-");
    }

    let expense_accounts_submitted = pair_has(raw_params, "expense_account_filter");
    let net_worth_accounts_submitted = pair_has(raw_params, "net_worth_account_filter");

    let active_exp_ids: Vec<i64> = accounts
        .iter()
        .filter(|a| a.account_type == "expenses" && !a.is_archived)
        .map(|a| a.id)
        .collect();
    let active_nw_ids: Vec<i64> = accounts
        .iter()
        .filter(|a| a.account_type == "net_worth" && !a.is_archived)
        .map(|a| a.id)
        .collect();
    let cat_ids_allowed: Vec<i64> = categories.iter().map(|c| c.id).collect();

    let expense_account_ids = valid_ids(
        &pair_get_all(raw_params, "expense_account_id"),
        &active_exp_ids,
        !expense_accounts_submitted,
    );
    let net_worth_account_ids = valid_ids(
        &pair_get_all(raw_params, "net_worth_account_id"),
        &active_nw_ids,
        !net_worth_accounts_submitted,
    );
    let category_ids = valid_ids(
        &pair_get_all(raw_params, "category_id"),
        &cat_ids_allowed,
        false,
    );

    let raw_nw_view = pair_get(raw_params, "net_worth_view").unwrap_or("total_accounts");
    let net_worth_view = if NET_WORTH_VIEWS.iter().any(|(v, _)| *v == raw_nw_view) {
        raw_nw_view.to_string()
    } else {
        "total_accounts".to_string()
    };

    let range_label = range_label(&preset, &date_from_display, &date_to_display);

    DashboardFilters {
        date_preset: preset,
        date_from,
        date_to,
        date_from_display,
        date_to_display,
        category_ids,
        expense_account_ids,
        net_worth_account_ids,
        expense_accounts_submitted,
        net_worth_accounts_submitted,
        net_worth_view,
        range_label,
    }
}

pub fn build_dashboard_view_model(
    filters: DashboardFilters,
    accounts: &[Account],
    categories: &[Category],
    expense_buckets: &[ExpenseMonthCategoryTotal],
    this_month_expenses: i64,
    balances: &[AccountMonthBalance],
) -> DashboardViewModel {
    let display_start_ym = date_to_ym(&filters.date_from);
    let display_end_ym = date_to_ym(&filters.date_to);

    let all_expense_month_totals = monthly_expense_totals(expense_buckets);
    let mut all_expense_months: Vec<String> = all_expense_month_totals.keys().cloned().collect();
    all_expense_months.sort();
    let all_trailing_averages =
        trailing_monthly_averages(&all_expense_month_totals, &all_expense_months, 12);
    let trailing_by_month: HashMap<&str, i64> = all_expense_months
        .iter()
        .zip(all_trailing_averages.iter())
        .map(|(m, &avg)| (m.as_str(), avg))
        .collect();

    let display_buckets: Vec<ExpenseMonthCategoryTotal> = expense_buckets
        .iter()
        .filter(|b| {
            (display_start_ym.is_empty() || b.month.as_str() >= display_start_ym.as_str())
                && (display_end_ym.is_empty() || b.month.as_str() <= display_end_ym.as_str())
        })
        .cloned()
        .collect();

    let expense_month_totals = monthly_expense_totals(&display_buckets);
    let mut expense_months: Vec<String> = expense_month_totals.keys().cloned().collect();
    expense_months.sort();
    let raw_max_expense = expense_months
        .iter()
        .map(|m| expense_month_totals[m].max(0))
        .max()
        .unwrap_or(1)
        .max(1);
    let max_expense = nice_axis_max(raw_max_expense);
    let trailing_averages: Vec<i64> = expense_months
        .iter()
        .map(|m| trailing_by_month.get(m.as_str()).copied().unwrap_or(0))
        .collect();

    let (expense_bars, expense_chart_legend) = expense_chart_bars(
        &display_buckets,
        &expense_months,
        &expense_month_totals,
        &trailing_averages,
        max_expense,
    );
    let expense_tooltips_json = serialize_tooltips(
        expense_bars
            .iter()
            .map(|b| ChartTooltipPayload {
                month: b.month.clone(),
                total: b.amt_fmt.clone(),
                segments: b
                    .segments
                    .iter()
                    .map(|s| TooltipSegment {
                        label: s.label.clone(),
                        value: s.value_fmt.clone(),
                        color: s.color.clone(),
                    })
                    .collect(),
            })
            .collect(),
    );

    // Category table: all months matching the active filter, ordered newest-month-first.
    let mut table_expense_months = expense_months.clone();
    table_expense_months.reverse();
    let (cat_month_rows, cat_footer_totals, cat_footer_total, cat_footer_avg) =
        category_month_table(
            &display_buckets,
            &table_expense_months,
            &expense_month_totals,
            &filters,
        );

    let selected_expenses: i64 = expense_month_totals.values().sum();
    let monthly_average = monthly_average(&expense_month_totals);
    let selected_expenses_subtitle = if expense_months.is_empty() {
        filters.range_label.clone()
    } else {
        let count = expense_months.len();
        let unit = if count == 1 { "mo" } else { "mos" };
        format!("{} · {count} {unit}", filters.range_label)
    };

    let active_exp_accounts: Vec<Account> = accounts
        .iter()
        .filter(|a| a.account_type == "expenses" && !a.is_archived)
        .cloned()
        .collect();
    let active_nw_accounts: Vec<Account> = accounts
        .iter()
        .filter(|a| a.account_type == "net_worth" && !a.is_archived)
        .cloned()
        .collect();
    let selected_nw_set: HashSet<i64> = filters.net_worth_account_ids.iter().copied().collect();
    let selected_nw_accounts: Vec<&Account> = active_nw_accounts
        .iter()
        .filter(|a| selected_nw_set.contains(&a.id))
        .collect();

    let (nw_months, account_balance_rows, total_balances, nw_trailing_averages) =
        net_worth_balances(&filters, &selected_nw_accounts, balances);

    let current_net_worth = total_balances.last().copied().unwrap_or(0);
    let (net_worth_mom_subtitle, net_worth_mom_positive) = net_worth_mom_summary(&total_balances);

    let raw_max_nw_total = total_balances
        .iter()
        .map(|&v| v.max(0))
        .max()
        .unwrap_or(1)
        .max(1);
    let max_nw_total = nice_axis_max(raw_max_nw_total);

    let (nw_chart_bars, nw_chart_legend) = net_worth_chart_bars(
        &filters,
        &account_balance_rows,
        &total_balances,
        &nw_months,
        max_nw_total,
    );
    let nw_tooltips_json = serialize_tooltips(
        nw_chart_bars
            .iter()
            .map(|b| ChartTooltipPayload {
                month: b.month.clone(),
                total: b.total_fmt.clone(),
                segments: b
                    .segments
                    .iter()
                    .map(|s| TooltipSegment {
                        label: s.label.clone(),
                        value: s.value_fmt.clone(),
                        color: s.color.clone(),
                    })
                    .collect(),
            })
            .collect(),
    );

    let expense_year_markers = year_markers(
        &expense_months,
        &trailing_averages,
        |avg| format!("{}/yr", cents_dollars(avg * 12)),
        "annualized spending",
    );
    let nw_year_markers = year_markers(
        &nw_months,
        &nw_trailing_averages,
        cents_dollars,
        "12-month avg",
    );

    // Net worth table: newest-month-first with MoM delta column and Total Net Worth footer.
    let nw_table_months: Vec<String> = nw_months
        .iter()
        .rev()
        .map(|m| dash_month_label(m))
        .collect();
    let nw_table_rows: Vec<NetWorthTableRow> = account_balance_rows
        .iter()
        .map(|(label, raw)| {
            let (mom_delta, mom_positive) = mom_delta_cell(raw);
            NetWorthTableRow {
                label: label.clone(),
                balances: raw.iter().rev().map(|&b| cents_dollars(b)).collect(),
                mom_delta,
                mom_positive,
            }
        })
        .collect();
    let nw_footer_balances: Vec<String> = total_balances
        .iter()
        .rev()
        .map(|&b| cents_dollars(b))
        .collect();
    let (nw_footer_mom_delta, nw_footer_mom_positive) = mom_delta_cell(&total_balances);

    let quick_presets =
        build_quick_preset_links(&filters, &active_exp_accounts, &active_nw_accounts);
    let (active_filter_chips, active_filter_count, has_non_default_filters) = build_filter_summary(
        &filters,
        &active_exp_accounts,
        &active_nw_accounts,
        categories,
    );

    DashboardViewModel {
        filters,
        quick_presets,
        active_filter_chips,
        active_filter_count,
        has_non_default_filters,
        categories: categories.to_vec(),
        expense_accounts: active_exp_accounts,
        net_worth_accounts: active_nw_accounts,
        this_month_expenses: cents_dollars(this_month_expenses),
        this_month_expenses_projection: year_projection(this_month_expenses),
        selected_expenses: cents_dollars(selected_expenses),
        selected_expenses_subtitle,
        avg_monthly_expenses: cents_dollars(monthly_average),
        avg_monthly_expenses_projection: year_projection(monthly_average),
        current_net_worth: cents_dollars(current_net_worth),
        net_worth_mom_subtitle,
        net_worth_mom_positive,
        expense_bars,
        expense_tooltips_json,
        expense_y_ticks: y_axis_ticks(max_expense),
        expense_chart_legend,
        expense_chart_width_style: chart_width_style(expense_months.len()),
        expense_trailing_avg_points: line_points(&trailing_averages, max_expense),
        expense_year_markers,
        expense_months: expense_months.iter().map(|m| dash_month_label(m)).collect(),
        cat_months: table_expense_months
            .iter()
            .map(|m| dash_month_label(m))
            .collect(),
        cat_month_rows,
        cat_footer_totals,
        cat_footer_total,
        cat_footer_avg,
        nw_months: nw_months.iter().map(|m| dash_month_label(m)).collect(),
        nw_table_months,
        nw_chart_width_style: chart_width_style(nw_months.len()),
        nw_y_ticks: y_axis_ticks(max_nw_total),
        nw_year_markers,
        nw_chart_bars,
        nw_tooltips_json,
        nw_chart_legend,
        nw_trailing_avg_points: line_points(&nw_trailing_averages, max_nw_total),
        nw_trailing_avg_values: nw_trailing_averages
            .iter()
            .map(|&v| cents_dollars(v))
            .collect(),
        nw_table_rows,
        nw_footer_balances,
        nw_footer_mom_delta,
        nw_footer_mom_positive,
    }
}

fn serialize_tooltips(payloads: Vec<ChartTooltipPayload>) -> String {
    serde_json::to_string(&payloads)
        .unwrap_or_else(|_| "[]".to_string())
        .replace("</", "<\\/")
}

fn nice_axis_max(raw_max_cents: i64) -> i64 {
    if raw_max_cents <= 100 {
        return raw_max_cents.max(1);
    }
    let dollars = (raw_max_cents as f64) / 100.0;
    let magnitude = 10f64.powf(dollars.log10().floor());
    for mult in [1.0, 1.2, 1.5, 2.0, 2.5, 3.0, 4.0, 5.0, 6.0, 8.0, 10.0] {
        let candidate = mult * magnitude;
        if candidate + 1e-9 >= dollars {
            return (candidate * 100.0).round() as i64;
        }
    }
    raw_max_cents
}

fn date_to_ym(date_underscore: &str) -> String {
    date_underscore
        .get(..7)
        .map(|s| s.replace('_', "-"))
        .unwrap_or_default()
}

fn shift_date_months_back(date_underscore: &str, months_back: i32) -> String {
    if date_underscore.len() < 7 {
        return String::new();
    }
    let mut parts = date_underscore.split('_');
    let Some(year) = parts.next().and_then(|s| s.parse::<i32>().ok()) else {
        return String::new();
    };
    let Some(month) = parts.next().and_then(|s| s.parse::<i32>().ok()) else {
        return String::new();
    };
    let mut y = year;
    let mut m = month - months_back;
    while m <= 0 {
        y -= 1;
        m += 12;
    }
    format!("{y:04}_{m:02}_01")
}

fn category_drilldown_href(category_id: Option<i64>, filters: &DashboardFilters) -> String {
    let cid = category_id.unwrap_or(0);
    let mut params = vec![
        "account_type=expenses".to_string(),
        format!("category_id={cid}"),
    ];
    if matches!(
        filters.date_preset.as_str(),
        "this_month" | "last_month" | "this_year" | "all_time"
    ) {
        params.push(format!("date_preset={}", filters.date_preset));
    } else {
        if !filters.date_from_display.is_empty() {
            params.push(format!("date_from={}", filters.date_from_display));
        }
        if !filters.date_to_display.is_empty() {
            params.push(format!("date_to={}", filters.date_to_display));
        }
    }
    format!("/finance/transactions?{}", params.join("&"))
}

fn y_axis_ticks(max_cents: i64) -> Vec<YAxisTick> {
    if max_cents <= 0 {
        return Vec::new();
    }
    [(100.0, max_cents), (50.0, max_cents / 2)]
        .into_iter()
        .map(|(pct, cents)| YAxisTick {
            label: compact_currency(cents),
            bottom_style: format!("bottom:{pct:.1}%"),
        })
        .collect()
}

fn format_signed_dollars(delta_cents: i64) -> String {
    if delta_cents > 0 {
        format!("+{}", cents_dollars(delta_cents))
    } else {
        cents_dollars(delta_cents)
    }
}

fn mom_delta_cell(chronological: &[i64]) -> (String, Option<bool>) {
    if chronological.len() < 2 {
        return ("—".to_string(), None);
    }
    let latest = chronological[chronological.len() - 1];
    let prev = chronological[chronological.len() - 2];
    let delta = latest - prev;
    if delta == 0 {
        return ("$0.00".to_string(), None);
    }
    (format_signed_dollars(delta), Some(delta > 0))
}

fn net_worth_mom_summary(chronological: &[i64]) -> (String, Option<bool>) {
    if chronological.len() < 2 {
        return (String::new(), None);
    }
    let latest = chronological[chronological.len() - 1];
    let prev = chronological[chronological.len() - 2];
    let delta = latest - prev;
    let positive = if delta == 0 { None } else { Some(delta > 0) };
    if prev != 0 {
        let pct = (delta as f64) / (prev.abs() as f64) * 100.0;
        let sign = if pct > 0.0 { "+" } else { "" };
        (
            format!(
                "{} ({sign}{pct:.1}%) vs prior mo",
                format_signed_dollars(delta)
            ),
            positive,
        )
    } else {
        (
            format!("{} vs prior mo", format_signed_dollars(delta)),
            positive,
        )
    }
}

fn build_quick_preset_links(
    filters: &DashboardFilters,
    active_exp_accounts: &[Account],
    active_nw_accounts: &[Account],
) -> Vec<QuickPresetLink> {
    let mut base_params: Vec<String> = Vec::new();
    if filters.net_worth_view != "total_accounts" {
        base_params.push(format!("net_worth_view={}", filters.net_worth_view));
    }
    if filters.expense_accounts_submitted
        || filters.expense_account_ids.len() != active_exp_accounts.len()
    {
        base_params.push("expense_account_filter=1".to_string());
        for id in &filters.expense_account_ids {
            base_params.push(format!("expense_account_id={id}"));
        }
    }
    if filters.net_worth_accounts_submitted
        || filters.net_worth_account_ids.len() != active_nw_accounts.len()
    {
        base_params.push("net_worth_account_filter=1".to_string());
        for id in &filters.net_worth_account_ids {
            base_params.push(format!("net_worth_account_id={id}"));
        }
    }
    for id in &filters.category_ids {
        base_params.push(format!("category_id={id}"));
    }

    QUICK_DATE_PRESETS
        .iter()
        .map(|(value, label)| {
            let mut params = vec![format!("date_preset={value}")];
            params.extend(base_params.iter().cloned());
            QuickPresetLink {
                value: (*value).to_string(),
                label: (*label).to_string(),
                href: format!("/finance/dashboard?{}", params.join("&")),
                active: filters.date_preset == *value,
            }
        })
        .collect()
}

fn build_filter_summary(
    filters: &DashboardFilters,
    active_exp_accounts: &[Account],
    active_nw_accounts: &[Account],
    categories: &[Category],
) -> (Vec<String>, usize, bool) {
    let mut chips = Vec::new();
    let mut drawer_filter_count = 0usize;

    if filters.date_preset == "custom"
        || filters.date_preset == "this_month"
        || filters.date_preset == "last_month"
    {
        chips.push(filters.range_label.clone());
    }

    if filters.net_worth_view != "total_accounts" {
        drawer_filter_count += 1;
        if let Some((_, lbl)) = NET_WORTH_VIEWS
            .iter()
            .find(|(v, _)| *v == filters.net_worth_view)
        {
            chips.push(format!("Net worth: {lbl}"));
        }
    }

    if !active_exp_accounts.is_empty()
        && filters.expense_account_ids.len() != active_exp_accounts.len()
    {
        drawer_filter_count += 1;
        if filters.expense_account_ids.is_empty() {
            chips.push("Expense accounts: None".to_string());
        } else {
            chips.push(format!(
                "Expense accounts: {}/{}",
                filters.expense_account_ids.len(),
                active_exp_accounts.len()
            ));
        }
    }

    if !filters.category_ids.is_empty() {
        drawer_filter_count += 1;
        let labels: Vec<&str> = categories
            .iter()
            .filter(|c| filters.category_ids.contains(&c.id))
            .map(|c| c.label.as_str())
            .collect();
        if labels.len() <= 2 && !labels.is_empty() {
            chips.push(format!("Categories: {}", labels.join(", ")));
        } else {
            chips.push(format!(
                "Categories: {} selected",
                filters.category_ids.len()
            ));
        }
    }

    if !active_nw_accounts.is_empty()
        && filters.net_worth_account_ids.len() != active_nw_accounts.len()
    {
        drawer_filter_count += 1;
        if filters.net_worth_account_ids.is_empty() {
            chips.push("Net worth accounts: None".to_string());
        } else {
            chips.push(format!(
                "Net worth accounts: {}/{}",
                filters.net_worth_account_ids.len(),
                active_nw_accounts.len()
            ));
        }
    }

    let has_non_default = drawer_filter_count > 0 || filters.date_preset != DEFAULT_DATE_PRESET;
    (chips, drawer_filter_count, has_non_default)
}

pub fn dash_month_label(yyyy_mm: &str) -> String {
    let mut parts = yyyy_mm.split('-');
    let Some(y) = parts.next().and_then(|s| s.parse::<i16>().ok()) else {
        return yyyy_mm.to_string();
    };
    let Some(m) = parts.next().and_then(|s| s.parse::<i8>().ok()) else {
        return yyyy_mm.to_string();
    };
    match Date::new(y, m, 1) {
        Ok(d) => d.strftime("%b '%y").to_string(),
        Err(_) => yyyy_mm.to_string(),
    }
}

fn monthly_expense_totals(buckets: &[ExpenseMonthCategoryTotal]) -> HashMap<String, i64> {
    let mut totals = HashMap::new();
    for b in buckets {
        *totals.entry(b.month.clone()).or_insert(0) += b.total_cents;
    }
    totals
}

fn category_month_table(
    buckets: &[ExpenseMonthCategoryTotal],
    months: &[String],
    month_totals: &HashMap<String, i64>,
    filters: &DashboardFilters,
) -> (Vec<CategoryMonthRow>, Vec<String>, String, String) {
    if months.is_empty() {
        return (Vec::new(), Vec::new(), cents_dollars(0), cents_dollars(0));
    }
    let month_set: HashSet<&str> = months.iter().map(String::as_str).collect();
    let mut totals_by_key: HashMap<(&str, &str), i64> = HashMap::new();
    let mut totals_by_cat: HashMap<&str, (i64, Option<i64>)> = HashMap::new();

    for b in buckets {
        if !month_set.contains(b.month.as_str()) {
            continue;
        }
        *totals_by_key
            .entry((b.category_label.as_str(), b.month.as_str()))
            .or_insert(0) += b.total_cents;
        let entry = totals_by_cat
            .entry(b.category_label.as_str())
            .or_insert((0, b.category_id));
        entry.0 += b.total_cents;
        if entry.1.is_none() && b.category_id.is_some() {
            entry.1 = b.category_id;
        }
    }

    let mut cats: Vec<(&str, i64, Option<i64>)> = totals_by_cat
        .into_iter()
        .map(|(cat, (total, cid))| (cat, total, cid))
        .collect();
    cats.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(b.0)));

    let month_count = months.len() as i64;
    let rows: Vec<CategoryMonthRow> = cats
        .into_iter()
        .map(|(category, total, cat_id)| {
            let totals = months
                .iter()
                .map(|m| {
                    let amt = totals_by_key
                        .get(&(category, m.as_str()))
                        .copied()
                        .unwrap_or(0);
                    if amt == 0 {
                        "—".to_string()
                    } else {
                        cents_dollars(amt)
                    }
                })
                .collect();
            let avg = total.div_euclid(month_count);
            CategoryMonthRow {
                category: category.to_string(),
                drilldown_href: category_drilldown_href(cat_id, filters),
                totals,
                total: cents_dollars(total),
                avg: cents_dollars(avg),
            }
        })
        .collect();

    let footer_totals: Vec<String> = months
        .iter()
        .map(|m| cents_dollars(month_totals.get(m).copied().unwrap_or(0)))
        .collect();
    let grand_total: i64 = months
        .iter()
        .map(|m| month_totals.get(m).copied().unwrap_or(0))
        .sum();
    let grand_avg = grand_total.div_euclid(month_count);

    (
        rows,
        footer_totals,
        cents_dollars(grand_total),
        cents_dollars(grand_avg),
    )
}

fn expense_chart_bars(
    buckets: &[ExpenseMonthCategoryTotal],
    months: &[String],
    month_totals: &HashMap<String, i64>,
    trailing_averages: &[i64],
    max_expense: i64,
) -> (Vec<ExpenseBar>, Vec<LegendItem>) {
    let mut totals_by_cat: HashMap<&str, i64> = HashMap::new();
    let mut values_by_month: HashMap<&str, HashMap<&str, i64>> = months
        .iter()
        .map(|m| (m.as_str(), HashMap::new()))
        .collect();

    for b in buckets {
        let Some(bucket) = values_by_month.get_mut(b.month.as_str()) else {
            continue;
        };
        if b.positive_cents > 0 {
            *bucket.entry(b.category_label.as_str()).or_insert(0) += b.positive_cents;
            *totals_by_cat.entry(b.category_label.as_str()).or_insert(0) += b.positive_cents;
        }
    }

    let mut category_order: Vec<&str> = totals_by_cat.keys().copied().collect();
    category_order.sort_by(|a, b| {
        totals_by_cat[b]
            .cmp(&totals_by_cat[a])
            .then_with(|| a.cmp(b))
    });

    let colors: HashMap<&str, &str> = category_order
        .iter()
        .enumerate()
        .map(|(i, &c)| (c, EXPENSE_COLORS[i % EXPENSE_COLORS.len()]))
        .collect();

    let legend = category_order
        .iter()
        .map(|&c| LegendItem {
            label: c.to_string(),
            color: colors[c].to_string(),
        })
        .collect();

    let bars = months
        .iter()
        .enumerate()
        .map(|(idx, m)| {
            let bucket = &values_by_month[m.as_str()];
            let segments: Vec<ChartSegment> = category_order
                .iter()
                .filter_map(|&c| {
                    let amt = bucket.get(c).copied().unwrap_or(0);
                    if amt > 0 {
                        Some(ChartSegment {
                            label: c.to_string(),
                            value_fmt: cents_abs(amt),
                            height_style: format!(
                                "height:{:.1}%",
                                (amt as f64) / (max_expense as f64) * 100.0
                            ),
                            color: colors[c].to_string(),
                        })
                    } else {
                        None
                    }
                })
                .collect();
            let total = month_totals[m];
            ExpenseBar {
                month: dash_month_label(m),
                amt_fmt: cents_dollars(total),
                total_compact: compact_currency(total),
                total_position_style: format!(
                    "bottom:{:.1}%",
                    (total.max(0) as f64) / (max_expense as f64) * 100.0
                ),
                trailing_avg_fmt: cents_dollars(trailing_averages[idx]),
                segments,
            }
        })
        .collect();

    (bars, legend)
}

fn monthly_average(month_totals: &HashMap<String, i64>) -> i64 {
    if month_totals.is_empty() {
        return 0;
    }
    let sum: i64 = month_totals.values().sum();
    sum.div_euclid(month_totals.len() as i64)
}

fn year_projection(monthly_amount: i64) -> String {
    format!("{}/year", cents_dollars(monthly_amount * 12))
}

fn compact_currency(cents: i64) -> String {
    let sign = if cents < 0 { "-" } else { "" };
    let dollars = (cents.unsigned_abs() as f64) / 100.0;
    if dollars < 999.5 {
        return format!("{sign}${dollars:.0}");
    }
    for (threshold, divisor, suffix) in [
        (999_500_000.0, 1_000_000_000.0, "b"),
        (999_500.0, 1_000_000.0, "m"),
        (999.5, 1_000.0, "k"),
    ] {
        if dollars >= threshold {
            let val = dollars / divisor;
            return if val < 10.0 {
                format!("{sign}${val:.1}{suffix}")
            } else {
                format!("{sign}${val:.0}{suffix}")
            };
        }
    }
    format!("{sign}${dollars:.0}")
}

fn trailing_monthly_averages(
    month_totals: &HashMap<String, i64>,
    months: &[String],
    window: usize,
) -> Vec<i64> {
    months
        .iter()
        .enumerate()
        .map(|(idx, _)| {
            let start = idx.saturating_sub(window - 1);
            let slice = &months[start..=idx];
            let total: i64 = slice.iter().map(|m| month_totals[m]).sum();
            total.div_euclid(slice.len() as i64)
        })
        .collect()
}

fn trailing_value_averages(values: &[i64], window: usize) -> Vec<i64> {
    values
        .iter()
        .enumerate()
        .map(|(idx, _)| {
            let start = idx.saturating_sub(window - 1);
            let slice = &values[start..=idx];
            let total: i64 = slice.iter().sum();
            total.div_euclid(slice.len() as i64)
        })
        .collect()
}

fn line_points(values: &[i64], max_value: i64) -> String {
    if values.is_empty() {
        return String::new();
    }
    if values.len() == 1 {
        let y = 100.0 - ((values[0].max(0) as f64) / (max_value as f64) * 100.0);
        return format!("50.0,{y:.1}");
    }
    let denom = (values.len() - 1) as f64;
    values
        .iter()
        .enumerate()
        .map(|(idx, &val)| {
            let x = (idx as f64) / denom * 100.0;
            let y = 100.0 - ((val.max(0) as f64) / (max_value as f64) * 100.0);
            format!("{x:.1},{y:.1}")
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn year_markers<F>(
    months: &[String],
    trailing_values: &[i64],
    formatter: F,
    value_label: &str,
) -> Vec<YearMarker>
where
    F: Fn(i64) -> String,
{
    let mut markers = Vec::new();
    if months.len() < 2 {
        return markers;
    }
    for idx in 1..months.len() {
        let prev_year = &months[idx - 1][..4];
        let year = &months[idx][..4];
        if year != prev_year {
            let value = if idx - 1 < trailing_values.len() {
                formatter(trailing_values[idx - 1])
            } else {
                String::new()
            };
            markers.push(YearMarker {
                year: year.to_string(),
                left_style: format!("left:{:.1}%", (idx as f64) / (months.len() as f64) * 100.0),
                value,
                value_label: value_label.to_string(),
            });
        }
    }
    markers
}

fn chart_width_style(month_count: usize) -> String {
    let min_width = 560usize.max(month_count * 44);
    format!("min-width:{min_width}px")
}

type NetWorthBalancesResult = (Vec<String>, Vec<(String, Vec<i64>)>, Vec<i64>, Vec<i64>);

fn net_worth_balances(
    filters: &DashboardFilters,
    accounts: &[&Account],
    balances: &[AccountMonthBalance],
) -> NetWorthBalancesResult {
    if accounts.is_empty() || balances.is_empty() {
        return (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    }
    let balance_months: Vec<String> = balances
        .iter()
        .filter(|b| !b.month.is_empty())
        .map(|b| b.month.clone())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    let display_months = display_months(filters, &balance_months);
    if display_months.is_empty() {
        return (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    }

    let mut bal_by_acct: HashMap<i64, HashMap<&str, i64>> =
        accounts.iter().map(|a| (a.id, HashMap::new())).collect();
    for row in balances {
        if let Some(map) = bal_by_acct.get_mut(&row.account_id) {
            map.insert(row.month.as_str(), row.balance);
        }
    }

    let proc_start = balance_months
        .first()
        .map(|b| b.as_str().min(display_months[0].as_str()))
        .unwrap_or(display_months[0].as_str());
    let proc_months = months_between(proc_start, display_months.last().unwrap());
    let display_set: HashSet<&str> = display_months.iter().map(String::as_str).collect();

    let mut account_rows = Vec::with_capacity(accounts.len());
    let mut totals = vec![0i64; display_months.len()];
    let mut proc_totals = vec![0i64; proc_months.len()];
    for acct in accounts {
        let map = &bal_by_acct[&acct.id];
        let mut prior = 0i64;
        let mut displayed = Vec::with_capacity(display_months.len());
        for (p_idx, m) in proc_months.iter().enumerate() {
            if let Some(&b) = map.get(m.as_str()) {
                prior = b;
            }
            proc_totals[p_idx] += prior;
            if display_set.contains(m.as_str()) {
                displayed.push(prior);
            }
        }
        for (idx, &b) in displayed.iter().enumerate() {
            totals[idx] += b;
        }
        account_rows.push((acct.label.clone(), displayed));
    }

    // Sort Net Worth accounts by latest balance descending (label ascending tie-breaker).
    account_rows.sort_by(|a, b| {
        let a_latest = a.1.last().copied().unwrap_or(0);
        let b_latest = b.1.last().copied().unwrap_or(0);
        b_latest.cmp(&a_latest).then_with(|| a.0.cmp(&b.0))
    });

    // Compute true 12-month trailing average across full history, then slice to display_months.
    let proc_trailing = trailing_value_averages(&proc_totals, 12);
    let display_trailing: Vec<i64> = proc_months
        .iter()
        .zip(proc_trailing)
        .filter(|(m, _)| display_set.contains(m.as_str()))
        .map(|(_, avg)| avg)
        .collect();

    (display_months, account_rows, totals, display_trailing)
}

fn net_worth_chart_bars(
    filters: &DashboardFilters,
    account_rows: &[(String, Vec<i64>)],
    total_balances: &[i64],
    months: &[String],
    max_total: i64,
) -> (Vec<NetWorthBar>, Vec<LegendItem>) {
    if months.is_empty() || total_balances.is_empty() {
        return (Vec::new(), Vec::new());
    }
    let max_total = max_total.max(1);

    if filters.net_worth_view == "total_only" {
        let bars = months
            .iter()
            .enumerate()
            .map(|(idx, m)| {
                let total = total_balances[idx];
                let pct = (total.max(0) as f64) / (max_total as f64) * 100.0;
                NetWorthBar {
                    month: dash_month_label(m),
                    total_fmt: cents_dollars(total),
                    total_compact: compact_currency(total),
                    total_position_style: format!("bottom:{pct:.1}%"),
                    segments: vec![ChartSegment {
                        label: "Total Net Worth".to_string(),
                        value_fmt: cents_dollars(total),
                        height_style: format!("height:{pct:.1}%"),
                        color: TOTAL_NW_COLOR.to_string(),
                    }],
                }
            })
            .collect();
        let legend = vec![LegendItem {
            label: "Total Net Worth".to_string(),
            color: TOTAL_NW_COLOR.to_string(),
        }];
        return (bars, legend);
    }

    let legend = account_rows
        .iter()
        .enumerate()
        .map(|(i, (label, _))| LegendItem {
            label: label.clone(),
            color: NW_COLORS[i % NW_COLORS.len()].to_string(),
        })
        .collect();

    let bars = months
        .iter()
        .enumerate()
        .map(|(m_idx, m)| {
            let mut segments = Vec::with_capacity(account_rows.len());
            let mut visible_stack_total = 0i64;
            for (a_idx, (label, raw)) in account_rows.iter().enumerate() {
                let val = raw[m_idx];
                visible_stack_total += val.max(0);
                segments.push(ChartSegment {
                    label: label.clone(),
                    value_fmt: cents_dollars(val),
                    height_style: format!(
                        "height:{:.1}%",
                        (val.max(0) as f64) / (max_total as f64) * 100.0
                    ),
                    color: NW_COLORS[a_idx % NW_COLORS.len()].to_string(),
                });
            }
            let total = total_balances[m_idx];
            let pos_pct = ((visible_stack_total as f64) / (max_total as f64) * 100.0).min(100.0);
            NetWorthBar {
                month: dash_month_label(m),
                total_fmt: cents_dollars(total),
                total_compact: compact_currency(total),
                total_position_style: format!("bottom:{pos_pct:.1}%"),
                segments,
            }
        })
        .collect();

    (bars, legend)
}

fn display_months(filters: &DashboardFilters, balance_months: &[String]) -> Vec<String> {
    if !filters.date_from.is_empty() || !filters.date_to.is_empty() {
        let start = if !filters.date_from.is_empty() {
            filters.date_from.replace('_', "-")[..7.min(filters.date_from.len())].to_string()
        } else {
            balance_months.first().cloned().unwrap_or_default()
        };
        let end = if !filters.date_to.is_empty() {
            filters.date_to.replace('_', "-")[..7.min(filters.date_to.len())].to_string()
        } else {
            balance_months.last().cloned().unwrap_or_default()
        };
        if !start.is_empty() && !end.is_empty() {
            return months_between(&start, &end);
        }
    }
    if balance_months.is_empty() {
        return Vec::new();
    }
    months_between(
        balance_months.first().unwrap(),
        balance_months.last().unwrap(),
    )
}

fn months_between(start_ym: &str, end_ym: &str) -> Vec<String> {
    let parse_ym = |s: &str| -> Option<(i32, i32)> {
        let p = s.get(..7)?;
        let mut it = p.split('-');
        let y = it.next()?.parse::<i32>().ok()?;
        let m = it.next()?.parse::<i32>().ok()?;
        if !(1..=12).contains(&m) {
            return None;
        }
        Some((y, m))
    };
    let (Some((mut cy, mut cm)), Some((ey, em))) = (parse_ym(start_ym), parse_ym(end_ym)) else {
        return Vec::new();
    };
    let mut months = Vec::new();
    while (cy, cm) <= (ey, em) {
        months.push(format!("{cy:04}-{cm:02}"));
        if cm == 12 {
            cy += 1;
            cm = 1;
        } else {
            cm += 1;
        }
    }
    months
}

fn valid_ids(raw_ids: &[&str], allowed_ids: &[i64], default_all: bool) -> Vec<i64> {
    let allowed: HashSet<i64> = allowed_ids.iter().copied().collect();
    let mut parsed = Vec::new();
    for raw in raw_ids {
        if let Ok(item) = raw.parse::<i64>() {
            if allowed.contains(&item) && !parsed.contains(&item) {
                parsed.push(item);
            }
        }
    }
    if !parsed.is_empty() {
        parsed
    } else if default_all {
        allowed_ids.to_vec()
    } else {
        Vec::new()
    }
}

fn normalize_iso_date(raw: &str) -> String {
    let s = raw.trim();
    let Some(prefix) = s.get(..10) else {
        return String::new();
    };
    match prefix.parse::<Date>() {
        Ok(d) => d.to_string(),
        Err(_) => String::new(),
    }
}

fn current_month_date_range(today: Date) -> (String, String) {
    let first = Date::new(today.year(), today.month(), 1).unwrap();
    let last = last_day_of_month(today.year(), today.month());
    (
        first.strftime("%Y_%m_%d").to_string(),
        last.strftime("%Y_%m_%d").to_string(),
    )
}

fn month_start_offset(current: Date, offset: i32) -> Date {
    let mut year = i32::from(current.year());
    let mut month = i32::from(current.month()) - offset;
    while month <= 0 {
        year -= 1;
        month += 12;
    }
    Date::new(year as i16, month as i8, 1).unwrap()
}

fn preset_dates(preset: &str, today: Date) -> (String, String) {
    match preset {
        "last_year_and_ytd" => {
            let last = last_day_of_month(today.year(), today.month());
            (
                format!("{:04}_01_01", today.year() - 1),
                last.strftime("%Y_%m_%d").to_string(),
            )
        }
        "this_month" => current_month_date_range(today),
        "last_month" => {
            let (py, pm) = if today.month() == 1 {
                (today.year() - 1, 12)
            } else {
                (today.year(), today.month() - 1)
            };
            let first = Date::new(py, pm, 1).unwrap();
            let last = last_day_of_month(py, pm);
            (
                first.strftime("%Y_%m_%d").to_string(),
                last.strftime("%Y_%m_%d").to_string(),
            )
        }
        "last_3_months" => {
            let first = month_start_offset(today, 2);
            let last = last_day_of_month(today.year(), today.month());
            (
                first.strftime("%Y_%m_%d").to_string(),
                last.strftime("%Y_%m_%d").to_string(),
            )
        }
        "last_6_months" => {
            let first = month_start_offset(today, 5);
            let last = last_day_of_month(today.year(), today.month());
            (
                first.strftime("%Y_%m_%d").to_string(),
                last.strftime("%Y_%m_%d").to_string(),
            )
        }
        "this_year" => {
            let last = last_day_of_month(today.year(), today.month());
            (
                format!("{:04}_01_01", today.year()),
                last.strftime("%Y_%m_%d").to_string(),
            )
        }
        _ => (String::new(), String::new()),
    }
}

fn range_label(preset: &str, date_from: &str, date_to: &str) -> String {
    if preset == "custom" {
        if !date_from.is_empty() && !date_to.is_empty() {
            return format!("{date_from} to {date_to}");
        }
        if !date_from.is_empty() {
            return format!("Since {date_from}");
        }
        if !date_to.is_empty() {
            return format!("Through {date_to}");
        }
    }
    DATE_PRESETS
        .iter()
        .find(|(v, _)| *v == preset)
        .map(|(_, l)| (*l).to_string())
        .unwrap_or_else(|| "Last year + YTD".to_string())
}
