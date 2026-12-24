use axum::extract::State;
use maud::{html, Markup};

use crate::platform::layout::{page_layout, theme_select};
use crate::platform::module::ModuleRegistry;
use crate::AppState;

pub fn hub_settings_page(registry: &ModuleRegistry) -> Markup {
    html! {
        header class="space-y-2" {
            p class="text-xs font-semibold uppercase tracking-[0.2em] text-primary" { "Personal Hub" }
            h1 class="cc-page-title text-4xl font-semibold text-base-content" { "Settings" }
            p class="text-sm cc-muted" {
                "Global preferences shared across " (registry.hub_name) "."
            }
        }
        section
            data-testid="hub-settings-theme-section"
            class="cc-glass rounded-2xl p-6 space-y-4"
        {
            div class="space-y-1" {
                h2 class="text-lg font-semibold text-base-content" { "Theme" }
                p class="text-sm cc-muted" {
                    "Choose a color theme applied across Hub Home and every module."
                }
            }
            div class="flex flex-col gap-2" {
                label for="hub-theme-picker" class="label-text" { "Choose theme" }
                (theme_select("hub-theme-picker", "", "w-full sm:w-56"))
                p class="text-xs cc-subtle" { "Saved locally on this device." }
            }
        }
    }
}

pub async fn get_hub_settings(State(state): State<AppState>) -> Markup {
    let title = format!("Settings · {}", state.registry.hub_name);
    page_layout(
        &state.registry,
        None,
        "hub-settings",
        hub_settings_page(&state.registry),
        Some(&title),
    )
}
