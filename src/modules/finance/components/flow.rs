use maud::{html, Markup};

use crate::modules::finance::services::flow::{FlowDetails, FlowPageData};

fn year_selector(data: &FlowPageData) -> Markup {
    let mut years = data.years.clone();
    if !years.contains(&data.selected_year) {
        years.push(data.selected_year);
        years.sort_by(|a, b| b.cmp(a));
    }
    html! {
        form method="get" action="/finance/flow" {
            label class="flex flex-col gap-1" {
                span class="text-xs font-medium cc-muted" { "Tax year" }
                select
                    name="year"
                    onchange="this.form.submit()"
                    data-testid="flow-year-select"
                    class="select select-bordered select-sm w-32"
                {
                    @for y in years {
                        option value=(y) selected[y == data.selected_year] { (y) }
                    }
                }
            }
        }
    }
}

fn summary_stat(label: &str, value: &str, detail: &str, value_cls: &str) -> Markup {
    let cls = if value_cls.is_empty() {
        "text-xl font-semibold text-base-content".to_string()
    } else {
        format!("text-xl font-semibold text-base-content {value_cls}")
    };
    html! {
        div class="cc-glass rounded-xl p-4 space-y-1" {
            p class="text-xs uppercase tracking-wider cc-subtle" { (label) }
            p class=(cls) { (value) }
            p class="text-xs cc-muted" { (detail) }
        }
    }
}

fn comparison_bar(
    label: &str,
    value_fmt: &str,
    value: i64,
    scale: i64,
    color_cls: &str,
    test_id: &str,
) -> Markup {
    let width = if scale != 0 {
        (value.unsigned_abs() as f64) / (scale as f64) * 50.0
    } else {
        0.0
    };
    let bar_style = if value > 0 {
        format!("left:50%;width:{width:.1}%")
    } else if value < 0 {
        format!("right:50%;width:{width:.1}%")
    } else {
        "left:calc(50% - 1px);width:2px".to_string()
    };

    html! {
        div data-testid=(test_id) data-comparison-value=(value) class="space-y-2" {
            div class="flex items-baseline justify-between gap-4" {
                p class="text-sm font-medium text-base-content" { (label) }
                p class="text-sm font-semibold font-mono text-base-content" { (value_fmt) }
            }
            div
                role="img"
                aria-label=(format!("{label}: {value_fmt}"))
                class="relative h-8 overflow-hidden rounded-lg bg-base-200/70"
            {
                span class="absolute inset-y-0 left-1/2 w-px bg-base-content/25" {}
                span style=(bar_style) class=(format!("absolute inset-y-1 rounded-md {color_cls}")) {}
            }
        }
    }
}

fn net_worth_comparison(d: &FlowDetails) -> Markup {
    let (status_label, status_cls) = match d.net_worth_comparison_status {
        "more" => (
            "Above cash flow",
            "text-success border-success/30 bg-success/10",
        ),
        "less" => (
            "Below cash flow",
            "text-warning border-warning/30 bg-warning/10",
        ),
        "matched" => ("Matched", "text-success border-success/30 bg-success/10"),
        _ => (
            "Comparison unavailable",
            "cc-muted border-base-300 bg-base-200/50",
        ),
    };

    html! {
        section data-testid="flow-net-worth-comparison" class="cc-glass rounded-2xl p-4 sm:p-6 space-y-5" {
            div class="flex flex-col gap-3 sm:flex-row sm:items-start sm:justify-between" {
                div class="space-y-1" {
                    h2 class="text-xl font-semibold text-base-content" { "Left over vs. net worth" }
                    p class="text-sm cc-muted" {
                        "Compare the year's cash-flow result with its recorded change in total net worth."
                    }
                }
                span
                    data-comparison-status=(d.net_worth_comparison_status)
                    class=(format!("rounded-full border px-3 py-1 text-xs font-medium {status_cls}"))
                {
                    (status_label)
                }
            }
            div class="grid gap-5 lg:grid-cols-2" {
                (comparison_bar(
                    &d.cash_flow_label,
                    &d.cash_flow_result_fmt,
                    d.cash_flow_result,
                    d.net_worth_comparison_scale,
                    if d.cash_flow_result >= 0 { "bg-success" } else { "bg-warning" },
                    "flow-comparison-cash-result",
                ))
                @if d.has_net_worth_activity {
                    (comparison_bar(
                        "Net Worth Change",
                        &d.net_worth_change_fmt,
                        d.net_worth_change,
                        d.net_worth_comparison_scale,
                        "bg-info",
                        "flow-comparison-net-worth",
                    ))
                } @else {
                    div data-testid="flow-comparison-net-worth" class="space-y-2" {
                        div class="flex items-baseline justify-between gap-4" {
                            p class="text-sm font-medium text-base-content" { "Net Worth Change" }
                            p class="text-sm font-semibold cc-muted" { "Not available" }
                        }
                        div class="flex h-8 items-center justify-center rounded-lg border border-dashed border-base-300 text-xs cc-subtle" {
                            "No recorded net-worth activity"
                        }
                    }
                }
            }
            div class="grid grid-cols-3 text-center" {
                span class="text-[11px] cc-subtle" { "Decrease / shortfall" }
                span class="text-[11px] cc-subtle" { "0" }
                span class="text-[11px] cc-subtle" { "Increase / left over" }
            }
            div class="space-y-1" {
                p data-testid="flow-comparison-message" class="text-sm font-medium text-base-content" {
                    (d.net_worth_comparison_message)
                }
                p class="text-xs cc-subtle" {
                    "Based on recorded activity across all net-worth accounts. Differences can reflect market returns, account-value changes, untracked cash flow, or timing."
                }
            }
        }
    }
}

fn flow_table(d: &FlowDetails) -> Markup {
    let mut rows: Vec<(&str, &str, &str)> = vec![
        ("Gross income", &d.gross_income_fmt, "Income"),
        ("Federal total tax", &d.federal_tax_fmt, "Tax"),
        ("State total tax", &d.state_tax_fmt, "Tax"),
        (
            "Income after listed taxes",
            &d.after_tax_income_fmt,
            "Available",
        ),
    ];
    for c in &d.categories {
        rows.push((&c.label, &c.amount_fmt, "Expense"));
    }
    if d.refunds != 0 {
        rows.push(("Expense refunds / credits", &d.refunds_fmt, "Inflow"));
    }
    if d.shortfall != 0 {
        rows.push(("Savings / debt used", &d.shortfall_fmt, "Shortfall"));
    } else {
        rows.push(("Left over", &d.left_over_fmt, "Result"));
    }
    if d.has_net_worth_activity {
        rows.push(("Net worth change", &d.net_worth_change_fmt, "Comparison"));
        rows.push((
            "Difference from cash flow",
            &d.net_worth_difference_fmt,
            "Comparison",
        ));
    }

    html! {
        section data-testid="flow-details" class="space-y-4" {
            div class="space-y-1" {
                h2 class="text-xl font-semibold text-base-content" { "Flow details" }
                p class="text-sm cc-muted" {
                    "Exact values used to construct the diagram and comparison."
                }
            }
            div class="cc-glass overflow-x-auto rounded-xl" {
                table class="table w-full text-sm" {
                    thead {
                        tr class="border-b border-base-300" {
                            th class="px-4 py-3 text-left font-medium cc-muted" { "Item" }
                            th class="px-4 py-3 text-left font-medium cc-muted" { "Type" }
                            th class="px-4 py-3 text-right font-medium cc-muted" { "Amount" }
                        }
                    }
                    tbody {
                        @for (label, amount, kind) in rows {
                            tr class="border-b border-base-300/60 last:border-0" {
                                td class="px-4 py-3 text-base-content" { (label) }
                                td class="px-4 py-3 cc-muted" { (kind) }
                                td class="px-4 py-3 text-right font-mono text-base-content" { (amount) }
                            }
                        }
                    }
                }
            }
        }
    }
}

pub fn flow_page(data: &FlowPageData, flow_script_url: &str) -> Markup {
    let header = html! {
        header {
            div class="flex flex-col gap-4 sm:flex-row sm:items-end sm:justify-between" {
                div class="space-y-2" {
                    h1 class="cc-page-title text-4xl font-semibold text-base-content" { "Flow" }
                    p class="text-sm cc-muted" {
                        "See how annual gross income moves through taxes, categorized expenses, and what remains."
                    }
                }
                (year_selector(data))
            }
        }
    };

    let Some(d) = &data.details else {
        return html! {
            (header)
            div data-testid="flow-empty-income" class="cc-glass rounded-2xl p-8 flex flex-col gap-3" {
                h2 class="text-xl font-semibold text-base-content" {
                    "No income summary for " (data.selected_year)
                }
                p class="text-sm cc-muted" {
                    "Add gross income and federal and state total tax for this year to build its flow."
                }
                a href="/finance/income" class="btn btn-primary btn-sm self-start" {
                    "Add annual income"
                }
            }
        };
    };

    let (result_label, result_value, result_cls) = if d.shortfall == 0 {
        ("Left Over", d.left_over_fmt.as_str(), "text-success")
    } else {
        (
            "Savings / Debt Used",
            d.shortfall_fmt.as_str(),
            "text-warning",
        )
    };
    let graph_json = serde_json::to_string(&d.graph).unwrap_or_else(|_| "{}".to_string());

    html! {
        (header)
        section data-testid="flow-summary" class="grid grid-cols-2 gap-4 lg:grid-cols-4" {
            (summary_stat("Gross Income", &d.gross_income_fmt, &format!("{} combined tax", d.tax_rate), ""))
            (summary_stat("Listed Taxes", &d.combined_tax_fmt, "Federal + state", ""))
            (summary_stat("Net Expenses", &d.net_expenses_fmt, "Expense credits included", ""))
            (summary_stat(result_label, result_value, "After listed taxes and expenses", result_cls))
        }
        (net_worth_comparison(d))
        section data-testid="flow-chart-section" class="cc-glass relative min-w-0 rounded-2xl p-4 sm:p-6 space-y-4" {
            div class="cc-flow-scroll" {
                div
                    data-flow-graph=(graph_json)
                    data-testid="flow-chart"
                    aria-label=(format!("Income flow for {}", data.selected_year))
                    class="cc-flow-chart"
                {}
            }
            div class="flex flex-wrap items-center gap-2" {
                span class="inline-block h-3 w-3 rounded-sm bg-success" {}
                span class="text-xs cc-muted" { "Income / left over" }
                span class="inline-block h-3 w-3 rounded-sm bg-error ml-2" {}
                span class="text-xs cc-muted" { "Taxes / expenses" }
                span class="inline-block h-3 w-3 rounded-sm bg-warning ml-2" {}
                span class="text-xs cc-muted" { "Shortfall funding" }
            }
            p class="text-xs cc-subtle" {
                "Hover or focus a node to trace its path. Select an expense category to open its transactions."
            }
            div id="flow-tooltip" data-testid="flow-tooltip" role="status" class="cc-flow-tooltip cc-glass hidden" {}
        }
        (flow_table(d))
        p data-testid="flow-method-note" class="text-xs cc-subtle" {
            "Income after listed taxes is not the same as paycheck take-home pay. Payroll taxes, benefits, and retirement deductions are outside this annual summary."
        }
        script src="https://cdn.jsdelivr.net/npm/d3@7.9.0/dist/d3.min.js" {}
        script src="https://cdn.jsdelivr.net/npm/d3-sankey@0.12.3/dist/d3-sankey.min.js" {}
        script src=(flow_script_url) {}
    }
}
