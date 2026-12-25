use std::collections::{HashMap, HashSet};

use jiff::civil::Date;
use rusqlite::Connection;

use crate::modules::finance::format::parse_budget_limit;
use crate::modules::finance::models::{
    BudgetPlan, Category, CategoryBreakdown, CategoryTotal, MonthlyBudget, MonthlyRolloverChange,
    Transaction, TransactionFilter,
};
use crate::modules::finance::repository::budget::BudgetRepository;
use crate::modules::finance::services::category::CategoryService;
use crate::modules::finance::services::transaction::TransactionService;
use crate::platform::dates::last_day_of_month;
use crate::platform::error::AppError;
use crate::platform::forms::encode_query;

pub fn category_breakdown(
    txns: &[Transaction],
    categories: Option<&[Category]>,
) -> CategoryBreakdown {
    let mut totals: HashMap<Option<i64>, CategoryTotal> = HashMap::new();
    if let Some(cats) = categories {
        for c in cats {
            totals.insert(
                Some(c.id),
                CategoryTotal {
                    category_id: Some(c.id),
                    label: c.label.clone(),
                    spending: 0,
                    credits: 0,
                    count: 0,
                },
            );
        }
    }
    for txn in txns {
        let key = txn.category_id;
        let entry = totals.entry(key).or_insert_with(|| CategoryTotal {
            category_id: key,
            label: match key {
                Some(_) if !txn.category_label.is_empty() => txn.category_label.clone(),
                _ => "Uncategorized".to_string(),
            },
            spending: 0,
            credits: 0,
            count: 0,
        });
        entry.spending += (-txn.amount).max(0);
        entry.credits += txn.amount.max(0);
        entry.count += 1;
    }

    let mut rows: Vec<CategoryTotal> = totals.into_values().collect();
    rows.sort_by(|a, b| {
        b.net_expenses()
            .cmp(&a.net_expenses())
            .then_with(|| a.label.to_lowercase().cmp(&b.label.to_lowercase()))
            .then_with(|| a.category_id.unwrap_or(0).cmp(&b.category_id.unwrap_or(0)))
    });

    let spending = rows.iter().map(|r| r.spending).sum();
    let credits = rows.iter().map(|r| r.credits).sum();
    let count = rows.iter().map(|r| r.count).sum();
    CategoryBreakdown {
        rows,
        spending,
        credits,
        count,
    }
}

pub fn month_bounds(month: &str) -> Result<(String, String), AppError> {
    let bytes = month.as_bytes();
    if bytes.len() != 7
        || bytes[4] != b'-'
        || !bytes[..4].iter().all(u8::is_ascii_digit)
        || !bytes[5..].iter().all(u8::is_ascii_digit)
    {
        return Err(AppError::Validation("month must be YYYY-MM".to_string()));
    }
    let year: i16 = month[..4]
        .parse()
        .map_err(|_| AppError::Validation("month must be a valid YYYY-MM".to_string()))?;
    let m: i8 = month[5..]
        .parse()
        .map_err(|_| AppError::Validation("month must be a valid YYYY-MM".to_string()))?;
    if year < 1 || !(1..=12).contains(&m) {
        return Err(AppError::Validation(
            "month must be a valid YYYY-MM".to_string(),
        ));
    }
    let last = last_day_of_month(year, m);
    Ok((
        format!("{year:04}_{m:02}_01"),
        format!("{year:04}_{m:02}_{:02}", last.day()),
    ))
}

pub fn adjacent_month(month: &str, offset: i32) -> String {
    let mut parts = month.split('-');
    let Some(y) = parts.next().and_then(|s| s.parse::<i32>().ok()) else {
        return String::new();
    };
    let Some(m) = parts.next().and_then(|s| s.parse::<i32>().ok()) else {
        return String::new();
    };
    let total = y * 12 + (m - 1) + offset;
    let ny = total.div_euclid(12);
    let nm = total.rem_euclid(12) + 1;
    if (1..=9999).contains(&ny) {
        format!("{ny:04}-{nm:02}")
    } else {
        String::new()
    }
}

pub fn transactions_url(
    month: &str,
    category_id: Option<i64>,
    category_filter: bool,
    date_from: &str,
    date_to: &str,
) -> String {
    let (first, last) = month_bounds(month).unwrap_or_default();
    let df = if !date_from.is_empty() {
        date_from.to_string()
    } else {
        first.replace('_', "-")
    };
    let dt = if !date_to.is_empty() {
        date_to.to_string()
    } else {
        last.replace('_', "-")
    };
    let mut params: Vec<(&str, String)> = vec![
        ("account_type", "expenses".to_string()),
        ("date_preset", "custom".to_string()),
        ("date_from", df),
        ("date_to", dt),
    ];
    if category_filter {
        params.push(("category_id", category_id.unwrap_or(0).to_string()));
    }
    let refs: Vec<(&str, &str)> = params.iter().map(|(k, v)| (*k, v.as_str())).collect();
    format!("/finance/transactions?{}", encode_query(&refs))
}

pub fn budget_year(raw: &str) -> Result<i64, AppError> {
    if raw.is_empty() || raw.len() > 4 || !raw.bytes().all(|b| b.is_ascii_digit()) {
        return Err(AppError::Validation("year must be YYYY".to_string()));
    }
    let year: i64 = raw
        .parse()
        .map_err(|_| AppError::Validation("year must be YYYY".to_string()))?;
    if !(1..=9999).contains(&year) {
        return Err(AppError::Validation(
            "year must be between 0001 and 9999".to_string(),
        ));
    }
    Ok(year)
}

#[derive(Clone, Debug)]
pub struct BarSegment {
    pub key: &'static str,
    pub label: &'static str,
    pub amount: i64,
    pub percent: f64,
}

#[derive(Clone, Debug)]
pub struct BudgetBar {
    pub segments: Vec<BarSegment>,
    pub boundary: Option<f64>,
}

pub fn budget_segments(contribution: i64, rollover: i64, spent: i64) -> BudgetBar {
    let available = (contribution + rollover).max(0);
    let base = (contribution + rollover.min(0)).max(0);
    let reserve = rollover.max(0);
    let used = spent.max(0);
    let parts = [
        ("spent", "Spent", used.min(available)),
        ("monthly", "Monthly remaining", (base - used).max(0)),
        (
            "rollover",
            "Rollover remaining",
            (reserve - (used - base).max(0)).max(0),
        ),
    ];
    let segments = if available > 0 {
        parts
            .into_iter()
            .filter(|(_, _, amt)| *amt > 0)
            .map(|(key, label, amount)| BarSegment {
                key,
                label,
                amount,
                percent: (amount as f64) * 100.0 / (available as f64),
            })
            .collect()
    } else {
        Vec::new()
    };
    let boundary = if rollover > 0 && contribution > 0 && available > 0 {
        Some((contribution as f64) * 100.0 / (available as f64))
    } else {
        None
    };
    BudgetBar { segments, boundary }
}

#[derive(Clone, Debug)]
pub struct CategoryBudgetView {
    pub category_id: Option<i64>,
    pub label: String,
    pub period: String,
    pub contribution: Option<i64>,
    pub rollover: i64,
    pub available: Option<i64>,
    pub remaining: Option<i64>,
    pub rollover_enabled: bool,
    pub annual_limit: Option<i64>,
    pub annual_expenses: i64,
    pub annual_remaining: Option<i64>,
    pub monthly_expenses: i64,
    pub monthly_as_of: Option<String>,
    pub annual_as_of: Option<String>,
    pub pace: Option<f64>,
    pub pace_amount_cents: Option<i64>,
    pub next_change: Option<MonthlyBudget>,
    pub next_plan: Option<BudgetPlan>,
    pub next_rollover: Option<MonthlyRolloverChange>,
    pub bar: BudgetBar,
    pub annual_bar: BudgetBar,
}

#[derive(Clone, Debug)]
pub struct BudgetPageData {
    pub view: String,
    pub year: i64,
    pub month: String,
    pub month_label: String,
    pub previous_month: String,
    pub next_month: String,
    pub breakdown: CategoryBreakdown,
    pub previous_breakdown: CategoryBreakdown,
    pub transactions_url: String,
    pub report_start: String,
    pub report_end: Option<String>,
    pub budgets: Vec<CategoryBudgetView>,
    pub annual_cutoff: Option<String>,
}

impl BudgetPageData {
    pub fn find_budget(&self, category_id: Option<i64>) -> Option<&CategoryBudgetView> {
        self.budgets.iter().find(|b| b.category_id == category_id)
    }
}

pub struct BudgetService;

impl BudgetService {
    pub fn validate_category(conn: &Connection, category_id: i64) -> Result<Option<i64>, AppError> {
        if category_id == 0 {
            return Ok(None);
        }
        let ids: HashSet<i64> = CategoryService::list(conn)?
            .into_iter()
            .map(|c| c.id)
            .collect();
        if !ids.contains(&category_id) {
            return Err(AppError::Validation(
                "budget category is invalid".to_string(),
            ));
        }
        Ok(Some(category_id))
    }

    fn plan_for(plans: &[BudgetPlan], category_id: Option<i64>, year: i64) -> BudgetPlan {
        let mut result = BudgetPlan {
            year,
            category_id,
            period: "monthly".to_string(),
            annual_amount_cents: None,
        };
        for plan in plans {
            if plan.category_id == category_id && plan.year <= year {
                result = plan.clone();
            }
        }
        result
    }

    fn contribution_for(
        changes: &[MonthlyBudget],
        category_id: Option<i64>,
        month: &str,
    ) -> Option<i64> {
        let mut amount = None;
        for change in changes {
            if change.category_id == category_id && change.month.as_str() <= month {
                amount = change.amount_cents;
            }
        }
        amount
    }

    fn rollover_enabled_for(
        changes: &[MonthlyRolloverChange],
        category_id: Option<i64>,
        month: &str,
    ) -> bool {
        let mut enabled = false;
        for change in changes {
            if change.category_id == category_id && change.month.as_str() <= month {
                enabled = change.enabled;
            }
        }
        enabled
    }

    pub fn save_limits(
        conn: &mut Connection,
        month: &str,
        raw_limits: &HashMap<i64, String>,
    ) -> Result<(), AppError> {
        month_bounds(month)?;
        let year: i64 = month[..4].parse().unwrap_or(2026);
        let plans = BudgetRepository::list_plans(conn)?;
        let changes = BudgetRepository::list(conn, "")?;
        let mut normalized = Vec::new();
        for (&raw_id, raw) in raw_limits {
            let category_id = Self::validate_category(conn, raw_id)?;
            if Self::plan_for(&plans, category_id, year).period == "annual" {
                return Err(AppError::Validation(
                    "annual categories must be edited using their annual budget".to_string(),
                ));
            }
            let amount = parse_budget_limit(raw).map_err(AppError::Validation)?;
            if amount != Self::contribution_for(&changes, category_id, month) {
                normalized.push(MonthlyBudget {
                    month: month.to_string(),
                    category_id,
                    amount_cents: amount,
                });
            }
        }
        if !normalized.is_empty() {
            BudgetRepository::save_changes(conn, &normalized, &[], &[])?;
        }
        Ok(())
    }

    pub fn save_category(
        conn: &mut Connection,
        raw_category_id: i64,
        month: &str,
        period: &str,
        raw_amount: &str,
        rollover: bool,
    ) -> Result<(), AppError> {
        month_bounds(month)?;
        let category_id = Self::validate_category(conn, raw_category_id)?;
        let year: i64 = month[..4].parse().unwrap_or(2026);
        if period != "monthly" && period != "annual" {
            return Err(AppError::Validation(
                "invalid budget type or rollover setting".to_string(),
            ));
        }
        let amount = parse_budget_limit(raw_amount).map_err(AppError::Validation)?;
        let all_plans = BudgetRepository::list_plans(conn)?;
        let all_limits = BudgetRepository::list(conn, "")?;
        let all_rollover = BudgetRepository::list_rollover(conn)?;

        let previous = Self::plan_for(&all_plans, category_id, year);
        let switching = previous.period != period;
        if switching && amount.is_none() {
            return Err(AppError::Validation(
                "enter an amount when changing budget type".to_string(),
            ));
        }

        let mut plans = Vec::new();
        let mut limits = Vec::new();
        let mut rollover_changes = Vec::new();

        if period == "annual" {
            if switching || amount != previous.annual_amount_cents {
                plans.push(BudgetPlan {
                    year,
                    category_id,
                    period: "annual".to_string(),
                    annual_amount_cents: amount,
                });
            }
        } else {
            if switching {
                plans.push(BudgetPlan {
                    year,
                    category_id,
                    period: "monthly".to_string(),
                    annual_amount_cents: None,
                });
            }
            let effective = if switching {
                format!("{year:04}-01")
            } else {
                month.to_string()
            };
            if amount != Self::contribution_for(&all_limits, category_id, &effective) {
                limits.push(MonthlyBudget {
                    month: effective,
                    category_id,
                    amount_cents: amount,
                });
            }
            if rollover != Self::rollover_enabled_for(&all_rollover, category_id, month) {
                rollover_changes.push(MonthlyRolloverChange {
                    month: month.to_string(),
                    category_id,
                    enabled: rollover,
                });
            }
        }

        if !plans.is_empty() || !limits.is_empty() || !rollover_changes.is_empty() {
            BudgetRepository::save_changes(conn, &limits, &plans, &rollover_changes)?;
        }
        Ok(())
    }

    pub fn clear_limits(conn: &mut Connection) -> Result<(), AppError> {
        BudgetRepository::clear(conn)
    }

    fn transactions(
        conn: &Connection,
        start: Date,
        end: Option<Date>,
    ) -> Result<Vec<Transaction>, AppError> {
        let Some(end_d) = end else {
            return Ok(Vec::new());
        };
        if end_d < start {
            return Ok(Vec::new());
        }
        TransactionService::list(
            conn,
            &TransactionFilter {
                date_from: start.strftime("%Y_%m_%d").to_string(),
                date_to: end_d.strftime("%Y_%m_%d").to_string(),
                account_type: "expenses".to_string(),
                ..Default::default()
            },
        )
    }

    pub fn build(
        conn: &Connection,
        requested_month: &str,
        view: &str,
        requested_year: &str,
        today: Date,
    ) -> Result<BudgetPageData, AppError> {
        if view != "monthly" && view != "annual" {
            return Err(AppError::Validation(
                "view must be monthly or annual".to_string(),
            ));
        }

        let mut month = if requested_month.is_empty() {
            today.strftime("%Y-%m").to_string()
        } else {
            requested_month.to_string()
        };
        month_bounds(&month)?;

        let month_year: i64 = month[..4].parse().unwrap_or(i64::from(today.year()));
        let mut year = if !requested_year.is_empty() {
            budget_year(requested_year)?
        } else {
            month_year
        };
        if view == "monthly" {
            year = month_year;
        } else if year != month_year {
            month = format!("{year:04}-{:02}", today.month());
        }

        let year_i16 = year as i16;
        let month_i8: i8 = month[5..].parse().unwrap_or(1);
        let first = Date::new(year_i16, month_i8, 1)
            .map_err(|_| AppError::Validation("invalid month".to_string()))?;
        let last = last_day_of_month(year_i16, month_i8);
        let annual_start = Date::new(year_i16, 1, 1).unwrap();
        let year_end = Date::new(year_i16, 12, 31).unwrap();
        let annual_end = today.min(if view == "annual" { year_end } else { last });
        let annual_cutoff = if annual_end >= annual_start {
            Some(annual_end)
        } else {
            None
        };
        let monthly_cutoff = if first <= today {
            Some(today.min(last))
        } else {
            None
        };

        let annual_txns = Self::transactions(conn, annual_start, annual_cutoff)?;
        let monthly_txns: Vec<Transaction> = annual_txns
            .iter()
            .filter(|t| t.date.get(..7).map(|s| s.replace('_', "-")).as_deref() == Some(&month))
            .cloned()
            .collect();

        let categories = CategoryService::list(conn)?;
        let mut current = category_breakdown(
            if view == "annual" {
                &annual_txns
            } else {
                &monthly_txns
            },
            Some(&categories),
        );
        if !current.rows.iter().any(|r| r.category_id.is_none()) {
            current.rows.push(CategoryTotal {
                category_id: None,
                label: "Uncategorized".to_string(),
                spending: 0,
                credits: 0,
                count: 0,
            });
        }

        let previous = adjacent_month(&month, -1);
        let next_month = adjacent_month(&month, 1);

        let prior = if view == "monthly" && !previous.is_empty() {
            let py: i16 = previous[..4].parse().unwrap_or(year_i16);
            let pm: i8 = previous[5..].parse().unwrap_or(1);
            let prev_first = Date::new(py, pm, 1).unwrap();
            let prev_last = last_day_of_month(py, pm);
            let prior_txns = Self::transactions(conn, prev_first, Some(today.min(prev_last)))?;
            category_breakdown(&prior_txns, None)
        } else if view == "annual" && year > 1 {
            let py = (year - 1) as i16;
            let prior_txns = Self::transactions(
                conn,
                Date::new(py, 1, 1).unwrap(),
                Some(today.min(Date::new(py, 12, 31).unwrap())),
            )?;
            category_breakdown(&prior_txns, None)
        } else {
            CategoryBreakdown::default()
        };

        let budgets = Self::build_budgets(
            conn,
            &month,
            year,
            annual_cutoff,
            monthly_cutoff,
            &current.rows,
            &annual_txns,
        )?;

        let report_start = if view == "annual" {
            annual_start
        } else {
            first
        };
        let report_end = if view == "annual" {
            annual_cutoff
        } else {
            monthly_cutoff
        };
        let report_start_str = report_start.to_string();
        let report_end_str = report_end.map(|d| d.to_string());
        let txns_url = transactions_url(
            &month,
            None,
            false,
            &report_start_str,
            report_end_str.as_deref().unwrap_or(&report_start_str),
        );

        Ok(BudgetPageData {
            view: view.to_string(),
            year,
            month,
            month_label: first.strftime("%B %Y").to_string(),
            previous_month: previous,
            next_month,
            breakdown: current,
            previous_breakdown: prior,
            transactions_url: txns_url,
            report_start: report_start_str,
            report_end: report_end_str,
            budgets,
            annual_cutoff: annual_cutoff.map(|d| d.to_string()),
        })
    }

    fn build_budgets(
        conn: &Connection,
        month: &str,
        year: i64,
        annual_cutoff: Option<Date>,
        monthly_cutoff: Option<Date>,
        rows: &[CategoryTotal],
        transactions: &[Transaction],
    ) -> Result<Vec<CategoryBudgetView>, AppError> {
        let mut expenses: HashMap<(String, Option<i64>), i64> = HashMap::new();
        let mut annual_expenses: HashMap<Option<i64>, i64> = HashMap::new();
        for txn in transactions {
            if let Some(m) = txn.date.get(..7).map(|s| s.replace('_', "-")) {
                *expenses.entry((m, txn.category_id)).or_insert(0) -= txn.amount;
            }
            *annual_expenses.entry(txn.category_id).or_insert(0) -= txn.amount;
        }

        let limits = BudgetRepository::list(conn, "")?;
        let plans = BudgetRepository::list_plans(conn)?;
        let rollover_changes = BudgetRepository::list_rollover(conn)?;

        let jan = format!("{year:04}-01");
        let year_i16 = year as i16;
        let is_leap = Date::new(year_i16, 2, 1)
            .map(|d| d.days_in_month() == 29)
            .unwrap_or(false);
        let year_days: i64 = if is_leap { 366 } else { 365 };
        let elapsed_days = annual_cutoff
            .map(|c| i64::from((c - Date::new(year_i16, 1, 1).unwrap()).get_days()) + 1);
        let pace = elapsed_days.map(|e| (e as f64) / (year_days as f64));

        let mut result = Vec::with_capacity(rows.len());
        for row in rows {
            let category_id = row.category_id;
            let plan = Self::plan_for(&plans, category_id, year);
            let mut contribution = Self::contribution_for(&limits, category_id, &jan);
            let mut enabled = Self::rollover_enabled_for(&rollover_changes, category_id, &jan);

            let amounts: HashMap<&str, Option<i64>> = limits
                .iter()
                .filter(|c| c.category_id == category_id)
                .map(|c| (c.month.as_str(), c.amount_cents))
                .collect();
            let flags: HashMap<&str, bool> = rollover_changes
                .iter()
                .filter(|c| c.category_id == category_id)
                .map(|c| (c.month.as_str(), c.enabled))
                .collect();

            let mut balance: i64 = 0;
            let mut annual_limit: Option<i64> = None;

            let mut sel_contribution: Option<i64> = None;
            let mut sel_rollover: i64 = 0;
            let mut sel_available: Option<i64> = None;
            let mut sel_remaining: Option<i64> = None;
            let mut sel_rollover_enabled = false;

            for number in 1..=12 {
                let period = format!("{year:04}-{number:02}");
                if let Some(&amt) = amounts.get(period.as_str()) {
                    contribution = amt;
                }
                if let Some(&flag) = flags.get(period.as_str()) {
                    if flag != enabled {
                        balance = 0;
                    }
                    enabled = flag;
                }
                let (incoming, available, remaining) = match contribution {
                    None => {
                        balance = 0;
                        (0, None, None)
                    }
                    Some(c) => {
                        annual_limit = Some(annual_limit.unwrap_or(0) + c);
                        let inc = if enabled { balance } else { 0 };
                        let avail = c + inc;
                        let spent = expenses
                            .get(&(period.clone(), category_id))
                            .copied()
                            .unwrap_or(0);
                        let rem = avail - spent;
                        balance = if enabled { rem } else { 0 };
                        (inc, Some(avail), Some(rem))
                    }
                };
                if period == month {
                    sel_contribution = contribution;
                    sel_rollover = incoming;
                    sel_available = available;
                    sel_remaining = remaining;
                    sel_rollover_enabled = enabled;
                }
            }

            if plan.period == "annual" {
                annual_limit = plan.annual_amount_cents;
            }
            let annual_spent = annual_expenses.get(&category_id).copied().unwrap_or(0);
            let monthly_spent = expenses
                .get(&(month.to_string(), category_id))
                .copied()
                .unwrap_or(0);
            let pace_amount_cents = match (annual_limit, elapsed_days) {
                (Some(lim), Some(el)) => Some(
                    ((i128::from(lim) * i128::from(el) + i128::from(year_days / 2))
                        / i128::from(year_days)) as i64,
                ),
                _ => None,
            };

            let next_change = limits
                .iter()
                .find(|c| c.category_id == category_id && c.month.as_str() > month)
                .cloned();
            let next_plan = plans
                .iter()
                .find(|p| p.category_id == category_id && p.year > year)
                .cloned();
            let next_rollover = rollover_changes
                .iter()
                .find(|c| c.category_id == category_id && c.month.as_str() > month)
                .cloned();

            result.push(CategoryBudgetView {
                category_id,
                label: row.label.clone(),
                period: plan.period,
                contribution: sel_contribution,
                rollover: sel_rollover,
                available: sel_available,
                remaining: sel_remaining,
                rollover_enabled: sel_rollover_enabled,
                annual_limit,
                annual_expenses: annual_spent,
                annual_remaining: annual_limit.map(|l| l - annual_spent),
                monthly_expenses: monthly_spent,
                monthly_as_of: monthly_cutoff.map(|d| d.to_string()),
                annual_as_of: annual_cutoff.map(|d| d.to_string()),
                pace,
                pace_amount_cents,
                next_change,
                next_plan,
                next_rollover,
                bar: budget_segments(sel_contribution.unwrap_or(0), sel_rollover, monthly_spent),
                annual_bar: budget_segments(annual_limit.unwrap_or(0), 0, annual_spent),
            });
        }

        Ok(result)
    }
}
