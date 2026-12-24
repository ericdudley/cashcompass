use std::collections::{BTreeSet, HashMap};

use rusqlite::Connection;
use serde::Serialize;

use crate::modules::finance::format::{cents_abs, cents_diff, cents_dollars};
use crate::modules::finance::models::{AnnualIncome, Transaction, TransactionFilter};
use crate::modules::finance::services::annual_income::AnnualIncomeService;
use crate::modules::finance::services::transaction::TransactionService;
use crate::platform::dates::local_today;
use crate::platform::error::AppError;
use crate::platform::forms::encode_query;

#[derive(Clone, Debug, Serialize)]
pub struct FlowNode {
    pub id: String,
    pub label: String,
    pub kind: String,
    pub value_cents: i64,
    pub value_fmt: String,
    pub percentage: String,
    pub percentage_label: String,
    pub url: String,
    pub group: String,
    pub group_label: String,
    pub sort_order: i64,
}

#[derive(Clone, Debug, Serialize)]
pub struct FlowLink {
    pub source: String,
    pub target: String,
    pub value: i64,
    pub label: String,
    pub value_fmt: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct FlowGraph {
    pub year: i64,
    pub gross_income: i64,
    pub after_tax_income: i64,
    pub nodes: Vec<FlowNode>,
    pub links: Vec<FlowLink>,
}

#[derive(Clone, Debug)]
pub struct FlowCategoryRow {
    pub category_id: Option<i64>,
    pub label: String,
    pub amount: i64,
    pub node_id: String,
    pub amount_fmt: String,
    pub transactions_url: String,
}

#[derive(Clone, Debug)]
pub struct FlowDetails {
    pub gross_income_fmt: String,
    pub federal_tax_fmt: String,
    pub state_tax_fmt: String,
    pub combined_tax_fmt: String,
    pub after_tax_income_fmt: String,
    pub net_expenses_fmt: String,
    pub refunds: i64,
    pub refunds_fmt: String,
    pub left_over_fmt: String,
    pub shortfall: i64,
    pub shortfall_fmt: String,
    pub cash_flow_result: i64,
    pub cash_flow_result_fmt: String,
    pub cash_flow_label: String,
    pub has_net_worth_activity: bool,
    pub net_worth_change: i64,
    pub net_worth_change_fmt: String,
    pub net_worth_difference_fmt: String,
    pub net_worth_comparison_scale: i64,
    pub net_worth_comparison_status: &'static str,
    pub net_worth_comparison_message: String,
    pub tax_rate: String,
    pub categories: Vec<FlowCategoryRow>,
    pub graph: FlowGraph,
}

#[derive(Clone, Debug)]
pub struct FlowPageData {
    pub years: Vec<i64>,
    pub selected_year: i64,
    pub details: Option<FlowDetails>,
}

pub struct FlowService;

impl FlowService {
    pub fn build(conn: &Connection, requested_year: &str) -> Result<FlowPageData, AppError> {
        let incomes = AnnualIncomeService::list(conn)?;
        let expense_history = TransactionService::list(
            conn,
            &TransactionFilter {
                account_type: "expenses".to_string(),
                ..Default::default()
            },
        )?;
        let years = Self::available_years(&incomes, &expense_history);
        let selected_year = Self::selected_year(requested_year, &incomes, &years);
        let income = if selected_year > 0 {
            AnnualIncomeService::get_by_year(conn, selected_year)?
        } else {
            None
        };

        let Some(income) = income else {
            return Ok(FlowPageData {
                years,
                selected_year,
                details: None,
            });
        };

        let txns = TransactionService::list(
            conn,
            &TransactionFilter {
                date_from: format!("{selected_year}_01_01"),
                date_to: format!("{selected_year}_12_31"),
                account_type: "expenses".to_string(),
                ..Default::default()
            },
        )?;
        let nw_txns = TransactionService::list(
            conn,
            &TransactionFilter {
                date_from: format!("{selected_year}_01_01"),
                date_to: format!("{selected_year}_12_31"),
                account_type: "net_worth".to_string(),
                ..Default::default()
            },
        )?;

        Ok(FlowPageData {
            years,
            selected_year,
            details: Some(build_flow_view_model(&income, &txns, &nw_txns)),
        })
    }

    fn available_years(incomes: &[AnnualIncome], txns: &[Transaction]) -> Vec<i64> {
        let mut set: BTreeSet<i64> = incomes.iter().map(|i| i.tax_year).collect();
        for txn in txns {
            if let Some(raw) = txn.date.get(..4) {
                if let Ok(y) = raw.parse::<i64>() {
                    set.insert(y);
                }
            }
        }
        set.into_iter().rev().collect()
    }

    fn selected_year(requested_year: &str, incomes: &[AnnualIncome], years: &[i64]) -> i64 {
        let requested = requested_year.trim().parse::<i64>().unwrap_or(0);
        if years.contains(&requested) {
            return requested;
        }
        if let Some(first) = incomes.first() {
            return first.tax_year;
        }
        if let Some(&first) = years.first() {
            return first;
        }
        i64::from(local_today().year())
    }
}

#[allow(clippy::too_many_arguments)]
fn make_node(
    node_id: &str,
    label: &str,
    kind: &str,
    value: i64,
    percentage_basis: i64,
    url: &str,
    group: &str,
    group_label: &str,
    sort_order: i64,
) -> FlowNode {
    let percentage = if percentage_basis != 0 {
        (value as f64) / (percentage_basis as f64) * 100.0
    } else {
        0.0
    };
    let percentage_label = if matches!(kind, "income" | "after_tax" | "tax") {
        "of gross income"
    } else {
        "of income after listed taxes"
    };
    FlowNode {
        id: node_id.to_string(),
        label: label.to_string(),
        kind: kind.to_string(),
        value_cents: value,
        value_fmt: cents_dollars(value),
        percentage: format!("{percentage:.1}%"),
        percentage_label: percentage_label.to_string(),
        url: url.to_string(),
        group: group.to_string(),
        group_label: group_label.to_string(),
        sort_order,
    }
}

fn make_link(source: &str, target: &str, value: i64, label: &str) -> FlowLink {
    FlowLink {
        source: source.to_string(),
        target: target.to_string(),
        value,
        label: label.to_string(),
        value_fmt: cents_dollars(value),
    }
}

fn flow_transactions_url(tax_year: i64, category_id: Option<i64>) -> String {
    let df = format!("{tax_year}-01-01");
    let dt = format!("{tax_year}-12-31");
    let cid_str = category_id.map(|c| c.to_string());
    let mut params: Vec<(&str, &str)> = vec![
        ("account_type", "expenses"),
        ("date_from", &df),
        ("date_to", &dt),
    ];
    if let Some(ref c) = cid_str {
        params.push(("category_id", c));
    }
    format!("/finance/transactions?{}", encode_query(&params))
}

pub fn build_flow_view_model(
    income: &AnnualIncome,
    txns: &[Transaction],
    net_worth_txns: &[Transaction],
) -> FlowDetails {
    let mut category_totals: HashMap<(Option<i64>, String), i64> = HashMap::new();
    for txn in txns {
        let label = if txn.category_label.is_empty() {
            "Uncategorized".to_string()
        } else {
            txn.category_label.clone()
        };
        *category_totals.entry((txn.category_id, label)).or_insert(0) += -txn.amount;
    }

    let mut positive_raw: Vec<(Option<i64>, String, i64)> = category_totals
        .iter()
        .filter(|(_, &amt)| amt > 0)
        .map(|((cid, lbl), &amt)| (*cid, lbl.clone(), amt))
        .collect();
    positive_raw.sort_by(|a, b| b.2.cmp(&a.2).then_with(|| a.1.cmp(&b.1)));

    let refunds: i64 = category_totals
        .values()
        .filter(|&&amt| amt < 0)
        .map(|&amt| -amt)
        .sum();
    let positive_expenses: i64 = positive_raw.iter().map(|r| r.2).sum();
    let net_expenses = positive_expenses - refunds;
    let after_tax = income.after_tax_income_cents();
    let cash_flow_result = after_tax - net_expenses;
    let left_over = cash_flow_result.max(0);
    let shortfall = (-cash_flow_result).max(0);
    let net_worth_change: i64 = net_worth_txns.iter().map(|t| t.amount).sum();
    let has_net_worth_activity = !net_worth_txns.is_empty();
    let net_worth_difference = net_worth_change - cash_flow_result;
    let cash_flow_label = if cash_flow_result >= 0 {
        "Left Over"
    } else {
        "Cash-flow Shortfall"
    };

    let mut nodes = vec![
        make_node(
            "gross",
            "Gross Income",
            "income",
            income.gross_income_cents,
            income.gross_income_cents,
            "",
            "",
            "",
            0,
        ),
        make_node(
            "after-tax",
            "Income After Listed Taxes",
            "after_tax",
            after_tax,
            income.gross_income_cents,
            "",
            "",
            "",
            0,
        ),
        make_node(
            "available",
            "Available Funds",
            "pool",
            after_tax + refunds + shortfall,
            after_tax,
            "",
            "",
            "",
            0,
        ),
    ];
    let mut links = Vec::new();

    if income.federal_tax_cents != 0 {
        nodes.push(make_node(
            "federal-tax",
            "Federal Tax",
            "tax",
            income.federal_tax_cents,
            income.gross_income_cents,
            "",
            "taxes",
            "Taxes",
            0,
        ));
        links.push(make_link(
            "gross",
            "federal-tax",
            income.federal_tax_cents,
            "Federal tax",
        ));
    }
    if income.state_tax_cents != 0 {
        nodes.push(make_node(
            "state-tax",
            "State Tax",
            "tax",
            income.state_tax_cents,
            income.gross_income_cents,
            "",
            "taxes",
            "Taxes",
            1,
        ));
        links.push(make_link(
            "gross",
            "state-tax",
            income.state_tax_cents,
            "State tax",
        ));
    }
    if after_tax != 0 {
        links.push(make_link(
            "gross",
            "after-tax",
            after_tax,
            "After listed taxes",
        ));
        links.push(make_link(
            "after-tax",
            "available",
            after_tax,
            "Available after listed taxes",
        ));
    }
    if refunds != 0 {
        nodes.push(make_node(
            "refunds",
            "Expense Refunds / Credits",
            "refund",
            refunds,
            after_tax,
            "",
            "",
            "",
            1,
        ));
        links.push(make_link(
            "refunds",
            "available",
            refunds,
            "Expense refunds and credits",
        ));
    }
    if shortfall != 0 {
        nodes.push(make_node(
            "shortfall",
            "Savings / Debt Used",
            "shortfall",
            shortfall,
            after_tax,
            "",
            "funding-gap",
            "Funding Gap",
            2,
        ));
        links.push(make_link(
            "shortfall",
            "available",
            shortfall,
            "Shortfall funding",
        ));
    }

    let mut categories = Vec::with_capacity(positive_raw.len());
    for (index, (category_id, label, amount)) in positive_raw.into_iter().enumerate() {
        let node_id = format!("category-{index}");
        let url = flow_transactions_url(income.tax_year, category_id);
        nodes.push(make_node(
            &node_id,
            &label,
            "expense",
            amount,
            after_tax,
            &url,
            "expenses",
            "Expenses",
            100 + index as i64,
        ));
        links.push(make_link("available", &node_id, amount, &label));
        categories.push(FlowCategoryRow {
            category_id,
            label,
            amount,
            node_id,
            amount_fmt: cents_dollars(amount),
            transactions_url: url,
        });
    }

    if left_over != 0 {
        nodes.push(make_node(
            "left-over",
            "Left Over",
            "leftover",
            left_over,
            after_tax,
            "",
            "left-over",
            "Left Over",
            10_000,
        ));
        links.push(make_link("available", "left-over", left_over, "Left over"));
    }

    let combined_tax = income.federal_tax_cents + income.state_tax_cents;
    let comparison_status = if !has_net_worth_activity {
        "unavailable"
    } else if net_worth_difference > 0 {
        "more"
    } else if net_worth_difference < 0 {
        "less"
    } else {
        "matched"
    };

    let comparison_message = if !has_net_worth_activity {
        "No net-worth activity was recorded for this year.".to_string()
    } else {
        let basis = if cash_flow_result >= 0 {
            "the recorded left over"
        } else {
            "the cash-flow result"
        };
        if net_worth_difference > 0 {
            format!(
                "Net worth change was {} more than {basis}.",
                cents_abs(net_worth_difference)
            )
        } else if net_worth_difference < 0 {
            format!(
                "Net worth change was {} less than {basis}.",
                cents_abs(net_worth_difference)
            )
        } else {
            format!("Net worth change matched {basis}.")
        }
    };

    let tax_rate_pct = if income.gross_income_cents != 0 {
        (combined_tax as f64) / (income.gross_income_cents as f64) * 100.0
    } else {
        0.0
    };

    FlowDetails {
        gross_income_fmt: cents_dollars(income.gross_income_cents),
        federal_tax_fmt: cents_dollars(income.federal_tax_cents),
        state_tax_fmt: cents_dollars(income.state_tax_cents),
        combined_tax_fmt: cents_dollars(combined_tax),
        after_tax_income_fmt: cents_dollars(after_tax),
        net_expenses_fmt: cents_dollars(net_expenses),
        refunds,
        refunds_fmt: cents_dollars(refunds),
        left_over_fmt: cents_dollars(left_over),
        shortfall,
        shortfall_fmt: cents_dollars(shortfall),
        cash_flow_result,
        cash_flow_result_fmt: cents_dollars(cash_flow_result),
        cash_flow_label: cash_flow_label.to_string(),
        has_net_worth_activity,
        net_worth_change,
        net_worth_change_fmt: cents_diff(net_worth_change),
        net_worth_difference_fmt: cents_diff(net_worth_difference),
        net_worth_comparison_scale: cash_flow_result.abs().max(net_worth_change.abs()).max(1),
        net_worth_comparison_status: comparison_status,
        net_worth_comparison_message: comparison_message,
        tax_rate: format!("{tax_rate_pct:.1}%"),
        categories,
        graph: FlowGraph {
            year: income.tax_year,
            gross_income: income.gross_income_cents,
            after_tax_income: after_tax,
            nodes,
            links,
        },
    }
}
