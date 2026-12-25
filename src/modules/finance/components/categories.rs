use maud::{html, Markup};

use crate::modules::finance::models::Category;
use crate::platform::feedback::form_error;
use crate::platform::layout::crud_page_layout;

pub fn category_card(cat: &Category) -> Markup {
    html! {
        div
            data-error-scope="true"
            id=(format!("category-{}", cat.id))
            data-label=(cat.label)
            data-testid="category-card"
            class="card cc-glass p-4 flex flex-col gap-3"
        {
            (form_error())
            div class="flex items-start justify-between gap-2" {
                p class="text-sm font-medium text-base-content" { (cat.label) }
                button
                    type="button"
                    class="btn btn-ghost btn-sm"
                    title="Edit label"
                    hx-get=(format!("/finance/partials/categories/{}/edit", cat.id))
                    hx-target=(format!("#category-{}", cat.id))
                    hx-swap="outerHTML"
                {
                    "✎"
                }
            }
            div class="flex items-center gap-2" {
                button
                    type="button"
                    class="btn btn-ghost btn-xs text-error ml-auto"
                    hx-delete=(format!("/finance/categories/{}", cat.id))
                    hx-target=(format!("#category-{}", cat.id))
                    hx-swap="outerHTML"
                    hx-confirm=(format!("Delete category '{}'? This cannot be undone.", cat.label))
                {
                    "Delete"
                }
            }
        }
    }
}

pub fn category_card_edit(cat: &Category) -> Markup {
    html! {
        div
            data-error-scope="true"
            id=(format!("category-{}", cat.id))
            data-label=(cat.label)
            data-testid="category-card"
            class="card cc-glass p-4 flex flex-col gap-3"
        {
            (form_error())
            input
                type="text"
                id=(format!("label-{}", cat.id))
                name="label"
                value=(cat.label)
                autofocus
                onkeydown="if(event.key==='Enter'){event.preventDefault();this.closest('[id^=category-]').querySelector('button[hx-put]').click()}"
                class="input input-bordered input-sm w-full";
            div class="flex gap-2" {
                button
                    type="button"
                    class="btn btn-primary btn-sm"
                    hx-put=(format!("/finance/categories/{}/label", cat.id))
                    hx-include=(format!("#label-{}", cat.id))
                    hx-target=(format!("#category-{}", cat.id))
                    hx-swap="outerHTML"
                {
                    "Save"
                }
                button
                    type="button"
                    class="btn btn-ghost btn-sm"
                    hx-get=(format!("/finance/partials/categories/{}", cat.id))
                    hx-target=(format!("#category-{}", cat.id))
                    hx-swap="outerHTML"
                {
                    "Cancel"
                }
            }
        }
    }
}

pub fn categories_list(cats: &[Category]) -> Markup {
    html! {
        div id="category-list" data-testid="categories" class="grid gap-3 md:grid-cols-2" {
            @if cats.is_empty() {
                div class="rounded-xl border border-dashed border-base-300 p-6 text-sm cc-muted" {
                    "No categories yet."
                }
            } @else {
                @for c in cats { (category_card(c)) }
            }
        }
    }
}

fn category_form() -> Markup {
    html! {
        div class="cc-crud-panel" {
            h2 class="text-sm font-semibold text-base-content/80" { "Add Category" }
            form
                data-error-scope="true"
                data-reset-on-success="true"
                hx-post="/finance/categories"
                hx-target="#category-list"
                hx-swap="outerHTML"
                class="cc-form-stack"
            {
                (form_error())
                div class="flex flex-col gap-1" {
                    label for="cat-label" class="label-text" { "Label" }
                    input
                        id="cat-label"
                        type="text"
                        name="label"
                        required
                        placeholder="e.g. Groceries"
                        class="input input-bordered w-full";
                }
                div class="cc-form-actions" {
                    button type="submit" class="btn btn-primary w-full sm:w-auto" { "Add category" }
                }
            }
        }
    }
}

pub fn categories_page(cats: &[Category]) -> Markup {
    let header = html! {
        header class="space-y-2" {
            h1 class="cc-page-title text-4xl font-semibold text-base-content" { "Categories" }
        }
    };
    crud_page_layout(header, category_form(), categories_list(cats))
}
