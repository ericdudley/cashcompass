use maud::{html, Markup};

use crate::modules::finance::format::{cents_dollars, cents_input};
use crate::modules::finance::models::AnnualIncome;
use crate::platform::dates::local_today;
use crate::platform::feedback::form_error;
use crate::platform::layout::crud_page_layout;

fn amount_stat(label: &str, cents: i64) -> Markup {
    html! {
        div class="rounded-xl bg-base-200/50 p-3 space-y-1" {
            p class="text-xs uppercase tracking-wider cc-subtle" { (label) }
            p class="font-mono text-base font-medium text-base-content" { (cents_dollars(cents)) }
        }
    }
}

fn money_input(
    label: &str,
    name: &str,
    cents: i64,
    required: bool,
    input_id: Option<&str>,
) -> Markup {
    let val = if cents != 0 {
        cents_input(cents)
    } else {
        String::new()
    };
    html! {
        label class="flex flex-col gap-1" {
            span class="label-text" { (label) }
            input
                id=[input_id]
                type="number"
                name=(name)
                value=(val)
                placeholder="0.00"
                min="0"
                step="0.01"
                required[required]
                class="input input-bordered w-full";
        }
    }
}

pub fn annual_income_card(income: &AnnualIncome) -> Markup {
    html! {
        div
            data-error-scope="true"
            id=(format!("annual-income-{}", income.id))
            data-testid="annual-income-card"
            data-year=(income.tax_year)
            class="cc-glass rounded-2xl p-5 space-y-5"
        {
            (form_error())
            div class="flex flex-wrap items-start justify-between gap-4" {
                div class="space-y-1" {
                    h2 class="text-2xl font-semibold text-base-content" { (income.tax_year) }
                    p class="text-sm cc-muted" {
                        (cents_dollars(income.after_tax_income_cents())) " after listed taxes"
                    }
                }
                div class="flex items-center gap-2" {
                    a href=(format!("/finance/flow?year={}", income.tax_year)) class="btn btn-primary btn-sm" {
                        "View flow"
                    }
                    button
                        type="button"
                        hx-get=(format!("/finance/partials/income/{}/edit", income.id))
                        hx-target=(format!("#annual-income-{}", income.id))
                        hx-swap="outerHTML"
                        class="btn btn-ghost btn-sm"
                    {
                        "Edit"
                    }
                }
            }
            div class="grid grid-cols-1 gap-3 sm:grid-cols-3" {
                (amount_stat("Gross income", income.gross_income_cents))
                (amount_stat("Federal total tax", income.federal_tax_cents))
                (amount_stat("State total tax", income.state_tax_cents))
            }
            @if !income.notes.is_empty() {
                p class="whitespace-pre-wrap text-sm cc-muted" { (income.notes) }
            }
            div class="flex" {
                button
                    type="button"
                    hx-delete=(format!("/finance/income/{}", income.id))
                    hx-target="#annual-income-list"
                    hx-swap="outerHTML"
                    hx-confirm=(format!("Delete annual income for {}?", income.tax_year))
                    class="btn btn-ghost btn-xs text-error ml-auto"
                {
                    "Delete"
                }
            }
        }
    }
}

pub fn annual_income_card_edit(income: &AnnualIncome) -> Markup {
    html! {
        form
            data-error-scope="true"
            id=(format!("annual-income-{}", income.id))
            hx-put=(format!("/finance/income/{}", income.id))
            hx-target="#annual-income-list"
            hx-swap="outerHTML"
            data-testid="annual-income-edit-form"
            data-year=(income.tax_year)
            class="cc-glass rounded-2xl p-5 space-y-4"
        {
            (form_error())
            div class="space-y-1" {
                h2 class="text-lg font-semibold text-base-content" { "Edit " (income.tax_year) }
                p class="text-xs cc-muted" {
                    "Amounts should match the totals reported on that year's returns."
                }
            }
            div class="grid grid-cols-1 gap-3 sm:grid-cols-3" {
                (money_input("Gross income", "gross_income", income.gross_income_cents, true, None))
                (money_input("Federal total tax", "federal_tax", income.federal_tax_cents, false, None))
                (money_input("State total tax", "state_tax", income.state_tax_cents, false, None))
            }
            label class="flex flex-col gap-1" {
                span class="label-text" { "Tax year" }
                input
                    type="number"
                    name="tax_year"
                    value=(income.tax_year)
                    min="1900"
                    max="9999"
                    required
                    class="input input-bordered w-full";
            }
            label class="flex flex-col gap-1" {
                span class="label-text" { "Notes" }
                textarea name="notes" rows="2" class="textarea textarea-bordered w-full" {
                    (income.notes)
                }
            }
            div class="flex gap-2" {
                button type="submit" class="btn btn-primary btn-sm" { "Save" }
                button
                    type="button"
                    hx-get=(format!("/finance/partials/income/{}", income.id))
                    hx-target=(format!("#annual-income-{}", income.id))
                    hx-swap="outerHTML"
                    class="btn btn-ghost btn-sm"
                {
                    "Cancel"
                }
            }
        }
    }
}

pub fn annual_income_list(incomes: &[AnnualIncome]) -> Markup {
    html! {
        div id="annual-income-list" class="flex flex-col gap-4" {
            @if incomes.is_empty() {
                div data-testid="annual-income-empty" class="rounded-2xl border border-dashed border-base-300 p-8 space-y-2" {
                    h2 class="text-lg font-semibold text-base-content" { "No annual income yet" }
                    p class="text-sm cc-muted" {
                        "Add a tax year to compare income, taxes, and categorized expenses on the Flow page."
                    }
                }
            } @else {
                @for inc in incomes { (annual_income_card(inc)) }
            }
        }
    }
}

fn annual_income_form(current_year: i16) -> Markup {
    html! {
        div class="cc-crud-panel" {
            div class="space-y-1" {
                h2 class="text-sm font-semibold text-base-content/80" { "Add tax year" }
                p class="text-xs cc-muted" {
                    "Use total tax liability, not withholding. Income after listed taxes is calculated automatically."
                }
            }
            form
                id="annual-income-form"
                data-error-scope="true"
                data-reset-on-success="true"
                hx-post="/finance/income"
                hx-target="#annual-income-list"
                hx-swap="outerHTML"
                class="cc-form-stack"
            {
                (form_error())
                label class="flex flex-col gap-1" {
                    span class="label-text" { "Tax year" }
                    input
                        id="income-tax-year"
                        type="number"
                        name="tax_year"
                        value=(current_year)
                        min="1900"
                        max="9999"
                        required
                        class="input input-bordered w-full";
                }
                (money_input("Gross income", "gross_income", 0, true, Some("income-gross")))
                (money_input("Federal total tax", "federal_tax", 0, false, Some("income-federal-tax")))
                (money_input("State total tax", "state_tax", 0, false, Some("income-state-tax")))
                label class="flex flex-col gap-1" {
                    span class="label-text" { "Notes (optional)" }
                    textarea
                        name="notes"
                        rows="3"
                        placeholder="Return lines used, unusual items, or other context"
                        class="textarea textarea-bordered w-full"
                    {}
                }
                button type="submit" class="btn btn-primary w-full sm:w-auto" { "Add annual income" }
            }
        }
    }
}

pub fn annual_income_page(incomes: &[AnnualIncome]) -> Markup {
    let header = html! {
        header class="space-y-2" {
            h1 class="cc-page-title text-4xl font-semibold text-base-content" { "Annual Income" }
            p class="text-sm cc-muted" {
                "Store one tax-return summary per year. CashCompass uses it for annual Flow reporting."
            }
        }
    };
    crud_page_layout(
        header,
        annual_income_form(local_today().year()),
        annual_income_list(incomes),
    )
}
