use axum::extract::State;
use maud::{html, Markup};

use crate::platform::layout::page_layout;
use crate::platform::module::{ModuleDescriptor, ModuleRegistry};
use crate::AppState;

fn module_card(module: &ModuleDescriptor) -> Markup {
    let nav_preview = if !module.nav_items.is_empty() {
        let extra = module.nav_items.len().saturating_sub(4);
        html! {
            div class="flex flex-wrap gap-1.5 pt-2" {
                @for item in module.nav_items.iter().take(4) {
                    span class="badge badge-ghost badge-sm text-xs" { (item.label) }
                }
                @if extra > 0 {
                    span class="badge badge-ghost badge-sm text-xs opacity-70" { "+" (extra) " more" }
                }
            }
        }
    } else {
        html! {
            div class="flex flex-wrap gap-1.5 pt-2" {
                span class="badge badge-ghost badge-sm text-xs" { "Single view" }
            }
        }
    };

    html! {
        a
            href=(module.entry_path)
            data-testid=(format!("hub-module-card-{}", module.id))
            class="group block h-full"
        {
            article class="cc-glass rounded-2xl p-6 flex flex-col gap-5 h-full transition-all hover:border-primary/40 hover:-translate-y-0.5" {
                div class="flex flex-col gap-2.5" {
                    div class="flex items-center justify-between gap-2" {
                        h2 class="text-xl font-semibold text-base-content group-hover:text-primary transition-colors" {
                            (module.name)
                        }
                        @if !module.badge.is_empty() {
                            span class="badge badge-primary badge-outline badge-sm" { (module.badge) }
                        }
                    }
                    p class="text-sm cc-muted leading-relaxed" { (module.description) }
                    (nav_preview)
                }
                div class="flex items-center gap-1.5 pt-4 border-t border-base-300/60 mt-auto" {
                    span class="text-sm font-medium text-primary" { "Open " (module.name) }
                    span class="text-primary transition-transform group-hover:translate-x-0.5" aria-hidden="true" { "→" }
                }
            }
        }
    }
}

pub fn hub_home_page(registry: &ModuleRegistry) -> Markup {
    html! {
        header class="space-y-2" {
            p class="text-xs font-semibold uppercase tracking-[0.2em] text-primary" { "Personal Hub" }
            h1 class="cc-page-title text-4xl font-semibold text-base-content" { (registry.hub_name) }
            p class="text-sm cc-muted max-w-2xl" {
                "Choose a module to jump into an isolated workspace."
            }
        }
        section
            data-testid="hub-module-grid"
            class="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-3 gap-6"
        {
            @for module in registry.modules() {
                (module_card(module))
            }
        }
    }
}

pub async fn get_hub_home(State(state): State<AppState>) -> Markup {
    page_layout(
        &state.registry,
        None,
        "hub",
        hub_home_page(&state.registry),
        None,
    )
}
