use std::collections::HashSet;

use maud::{html, Markup, PreEscaped};

pub struct ChecklistItem<'a> {
    pub id: i64,
    pub label: &'a str,
}

const CHECKLIST_SCRIPT: &str = r#"
(() => {
  if (window.cashCompassChecklistFiltersReady) return;
  window.cashCompassChecklistFiltersReady = true;

  const roots = () => Array.from(document.querySelectorAll('[data-cc-checklist]'));
  const inputs = (root) => Array.from(root.querySelectorAll('[data-cc-checklist-input]'));

  const closeOthers = (activeRoot) => {
    roots().forEach((root) => {
      if (root !== activeRoot) root.classList.remove('cc-open');
    });
  };

  const update = (root) => {
    const allInputs = inputs(root);
    const checked = allInputs.filter((input) => input.checked);
    const summary = root.querySelector('[data-cc-checklist-summary]');
    if (!summary) return;

    if (checked.length === 0) {
      summary.textContent = root.dataset.emptySummary || 'None';
    } else {
      const labels = checked.map((input) => {
        const row = input.closest('[data-cc-checklist-row]');
        return row?.textContent?.trim();
      }).filter(Boolean);
      summary.textContent = labels.join(', ');
    }
  };

  const dispatchChange = (root) => {
    const firstInput = inputs(root)[0];
    firstInput?.dispatchEvent(new Event('change', { bubbles: true }));
  };

  document.addEventListener('click', (event) => {
    const button = event.target.closest('[data-cc-checklist-button]');
    if (button) {
      const root = button.closest('[data-cc-checklist]');
      if (!root) return;
      const willOpen = !root.classList.contains('cc-open');
      closeOthers(root);
      root.classList.toggle('cc-open', willOpen);
      if (willOpen) {
        const search = root.querySelector('[data-cc-checklist-search]');
        setTimeout(() => search?.focus(), 0);
      }
      return;
    }

    const allButton = event.target.closest('[data-cc-checklist-all]');
    if (allButton) {
      const root = allButton.closest('[data-cc-checklist]');
      inputs(root).forEach((input) => { input.checked = true; });
      update(root);
      dispatchChange(root);
      root.classList.remove('cc-open');
      return;
    }

    const clearButton = event.target.closest('[data-cc-checklist-clear]');
    if (clearButton) {
      const root = clearButton.closest('[data-cc-checklist]');
      inputs(root).forEach((input) => { input.checked = false; });
      update(root);
      dispatchChange(root);
      root.classList.remove('cc-open');
      return;
    }

    if (!event.target.closest('[data-cc-checklist]')) {
      closeOthers(null);
    }
  });

  document.addEventListener('input', (event) => {
    if (!event.target.matches('[data-cc-checklist-search]')) return;
    const root = event.target.closest('[data-cc-checklist]');
    const query = event.target.value.trim().toLowerCase();
    root.querySelectorAll('[data-cc-checklist-row]').forEach((row) => {
      row.classList.toggle('hidden', query && !row.dataset.ccChecklistText.includes(query));
    });
  });

  document.addEventListener('change', (event) => {
    if (!event.target.matches('[data-cc-checklist-input]')) return;
    const root = event.target.closest('[data-cc-checklist]');
    update(root);
    root.classList.remove('cc-open');
  });

  document.addEventListener('keydown', (event) => {
    if (event.key === 'Escape') closeOthers(null);
  });

  document.addEventListener('DOMContentLoaded', () => roots().forEach(update));
  document.body.addEventListener('htmx:afterSwap', () => roots().forEach(update));
  roots().forEach(update);
})();
"#;

#[allow(clippy::too_many_arguments)]
pub fn checklist_filter(
    label: &str,
    name: &str,
    items: &[ChecklistItem<'_>],
    selected_ids: &HashSet<i64>,
    testid: &str,
    help_text: &str,
    empty_summary: &str,
    all_summary: &str,
) -> Markup {
    let lower_label = label.to_lowercase();
    html! {
        div class="form-control" {
            span class="text-xs font-medium cc-muted" { (label) }
            div
                data-cc-checklist="true"
                data-empty-summary=(empty_summary)
                data-all-summary=(all_summary)
                data-testid=(testid)
                class="cc-checklist"
            {
                button
                    type="button"
                    data-cc-checklist-button="true"
                    class="cc-checklist-button"
                {
                    span data-cc-checklist-summary="true" class="cc-checklist-summary" {
                        (empty_summary)
                    }
                }
                div class="cc-checklist-panel cc-glass" {
                    input
                        type="search"
                        placeholder=(format!("Search {lower_label}..."))
                        data-cc-checklist-search="true"
                        data-testid=(format!("{testid}-search"))
                        class="input input-bordered input-sm w-full";
                    div class="flex justify-end gap-1" {
                        button type="button" data-cc-checklist-all="true" class="btn btn-xs btn-ghost" { "All" }
                        button type="button" data-cc-checklist-clear="true" class="btn btn-xs btn-ghost" { "Clear" }
                    }
                    div class="cc-checklist-options" {
                        @if items.is_empty() {
                            p class="text-sm cc-muted" { "No " (lower_label) " available." }
                        } @else {
                            @for item in items {
                                label
                                    data-cc-checklist-row="true"
                                    data-cc-checklist-text=(item.label.to_lowercase())
                                    class="cc-checklist-row"
                                {
                                    input
                                        type="checkbox"
                                        name=(name)
                                        value=(item.id)
                                        checked[selected_ids.contains(&item.id)]
                                        data-cc-checklist-input="true"
                                        class="checkbox checkbox-xs";
                                    span class="text-sm text-base-content" { (item.label) }
                                }
                            }
                        }
                    }
                }
            }
            @if !help_text.is_empty() {
                p class="text-xs cc-subtle mt-1" { (help_text) }
            }
            script { (PreEscaped(CHECKLIST_SCRIPT)) }
        }
    }
}
