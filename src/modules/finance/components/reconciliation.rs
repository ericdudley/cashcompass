use std::collections::{HashMap, HashSet};

use maud::{html, Markup, PreEscaped};

use crate::modules::finance::format::{cents_diff, cents_dollars, parse_cents};
use crate::modules::finance::services::reconciliation::ReconciliationRow;

fn diff_tone_cls(cents: Option<i64>) -> &'static str {
    match cents {
        Some(c) if c > 0 => "text-success",
        Some(c) if c < 0 => "text-error",
        _ => "cc-muted",
    }
}

fn server_diff(latest_value: &str, current_balance: i64) -> (String, &'static str) {
    let raw = latest_value.trim();
    if raw.is_empty() {
        return ("—".to_string(), diff_tone_cls(None));
    }
    match parse_cents(raw)
        .ok()
        .and_then(|c| c.checked_sub(current_balance))
    {
        Some(diff) => (cents_diff(diff), diff_tone_cls(Some(diff))),
        None => ("Invalid".to_string(), "text-error"),
    }
}

const RECONCILE_SCRIPT: &str = r#"
(() => {
  const formatCents = (cents) => {
    const abs = Math.abs(cents);
    const dollars = Math.floor(abs / 100).toLocaleString('en-US');
    const centsPart = String(abs % 100).padStart(2, '0');
    if (cents > 0) return `+$${dollars}.${centsPart}`;
    if (cents < 0) return `-$${dollars}.${centsPart}`;
    return `$${dollars}.${centsPart}`;
  };
  const parseCents = (raw) => {
    const value = (raw || '').trim();
    if (!value) return null;
    const normalized = value.replace(/[$,]/g, '');
    if (!/^-?(?:\d+|\d*\.\d{1,2})$/.test(normalized)) return Number.NaN;
    return Math.round(Number(normalized) * 100);
  };
  const sync = () => {
    let total = 0;
    let hasInvalid = false;
    document.querySelectorAll('[data-testid="reconcile-row"]').forEach((row) => {
      const input = row.querySelector('[data-reconcile-input="true"]');
      const diffNode = row.querySelector('[data-reconcile-diff="true"]');
      const currentBalance = Number(row.dataset.currentBalanceCents || '0');
      const parsed = parseCents(input?.value || '');
      input?.classList.remove('input-error');
      diffNode?.classList.remove('text-success', 'text-error', 'cc-muted');
      if (parsed === null) {
        diffNode.textContent = '—';
        diffNode.classList.add('cc-muted');
        return;
      }
      if (Number.isNaN(parsed)) {
        hasInvalid = true;
        input?.classList.add('input-error');
        diffNode.textContent = 'Invalid';
        diffNode.classList.add('text-error');
        return;
      }
      const diff = parsed - currentBalance;
      total += diff;
      diffNode.textContent = formatCents(diff);
      diffNode.classList.add(diff > 0 ? 'text-success' : diff < 0 ? 'text-error' : 'cc-muted');
    });
    const totalNode = document.getElementById('reconcile-total-diff');
    if (!totalNode) return;
    totalNode.classList.remove('text-success', 'text-error', 'cc-muted');
    if (hasInvalid) {
      totalNode.textContent = 'Invalid';
      totalNode.classList.add('text-error');
      return;
    }
    totalNode.textContent = formatCents(total);
    totalNode.classList.add(total > 0 ? 'text-success' : total < 0 ? 'text-error' : 'cc-muted');
  };
  document.addEventListener('input', (event) => {
    if (event.target instanceof HTMLElement && event.target.matches('[data-reconcile-input="true"]')) {
      sync();
    }
  });
  document.addEventListener('DOMContentLoaded', sync);
  sync();
})();
"#;

pub fn reconciliation_page(
    rows: &[ReconciliationRow],
    latest_values: &HashMap<i64, String>,
    invalid_accounts: &HashSet<i64>,
    success_count: usize,
    status_msg: &str,
    error_msg: &str,
) -> Markup {
    html! {
        section data-testid="reconcile-summary" class="space-y-2" {
            div class="space-y-2" {
                h1 class="cc-page-title text-4xl font-semibold text-base-content" { "Reconcile Net Worth" }
                p class="text-sm cc-muted" {
                    "Enter the latest real-world balances. Saving creates balance adjustment transactions dated today."
                }
            }
        }
        @if success_count > 0 {
            @let noun = if success_count == 1 { "adjustment" } else { "adjustments" };
            div data-testid="reconcile-alert-success" class="alert alert-success shadow-sm" {
                "Created " (success_count) " " (noun) "."
            }
        } @else if !status_msg.is_empty() {
            div data-testid="reconcile-alert-status" class="alert alert-info shadow-sm" {
                (status_msg)
            }
        }
        @if !error_msg.is_empty() {
            div data-testid="reconcile-alert-error" class="alert alert-error shadow-sm" {
                "Error: " (error_msg)
            }
        }
        section class="space-y-4" {
            form
                data-testid="reconcile-form"
                action="/finance/accounts/reconcile"
                method="POST"
                class="space-y-4"
            {
                div class="cc-glass overflow-x-auto rounded-2xl" {
                    table class="table table-fixed min-w-[52rem] w-full text-sm" {
                        colgroup {
                            col;
                            col class="w-44";
                            col class="w-56";
                            col class="w-36";
                        }
                        thead {
                            tr class="border-b border-base-300" {
                                th class="px-4 py-3 text-left font-medium cc-muted" { "Account" }
                                th class="w-44 px-4 py-3 text-right font-medium cc-muted" { "Current Balance" }
                                th class="w-56 px-4 py-3 text-left font-medium cc-muted" { "Latest Balance" }
                                th class="w-36 px-4 py-3 text-right font-medium cc-muted" { "Diff" }
                            }
                        }
                        tbody {
                            @if rows.is_empty() {
                                tr {
                                    td colspan="4" class="px-4 py-6 text-sm cc-muted text-center" {
                                        "No active net worth accounts."
                                    }
                                }
                            } @else {
                                @for row in rows {
                                    @let latest_value = latest_values.get(&row.account.id).map(String::as_str).unwrap_or("");
                                    @let (diff_text, diff_cls) = server_diff(latest_value, row.current_balance);
                                    @let input_cls = if invalid_accounts.contains(&row.account.id) {
                                        "input input-bordered w-full font-mono input-error"
                                    } else {
                                        "input input-bordered w-full font-mono"
                                    };
                                    tr
                                        data-testid="reconcile-row"
                                        data-account-id=(row.account.id)
                                        data-current-balance-cents=(row.current_balance)
                                        data-label=(row.account.label)
                                        class="border-b border-base-300/70 align-top"
                                    {
                                        td data-testid="reconcile-account-label" class="px-4 py-3" {
                                            div class="space-y-1" {
                                                p class="font-medium text-base-content" { (row.account.label) }
                                                p class="text-xs cc-subtle" { "net worth" }
                                            }
                                        }
                                        td data-testid="reconcile-current-balance" class="px-4 py-3 text-right text-base-content" {
                                            span class="block w-full font-mono" { (cents_dollars(row.current_balance)) }
                                        }
                                        td class="px-4 py-3" {
                                            input
                                                type="text"
                                                name=(format!("latest_balance_{}", row.account.id))
                                                value=(latest_value)
                                                placeholder="0.00"
                                                autocomplete="off"
                                                data-reconcile-input="true"
                                                data-account-id=(row.account.id)
                                                class=(input_cls);
                                        }
                                        td data-testid="reconcile-diff" class="px-4 py-3 text-right" {
                                            span
                                                data-reconcile-diff="true"
                                                data-account-id=(row.account.id)
                                                class=(format!("block w-full font-mono {diff_cls}"))
                                            {
                                                (diff_text)
                                            }
                                        }
                                    }
                                }
                            }
                        }
                        tfoot {
                            tr class="border-t border-base-300" {
                                td colspan="3" class="px-4 py-3 text-right font-medium text-base-content" { "Total Diff" }
                                td class="px-4 py-3 text-right" {
                                    span
                                        id="reconcile-total-diff"
                                        data-testid="reconcile-total-diff"
                                        class="block w-full font-mono cc-muted"
                                    {
                                        "$0.00"
                                    }
                                }
                            }
                        }
                    }
                }
                div class="flex justify-end" {
                    button type="submit" class="btn btn-primary" { "Save Adjustments" }
                }
            }
        }
        script { (PreEscaped(RECONCILE_SCRIPT)) }
    }
}
