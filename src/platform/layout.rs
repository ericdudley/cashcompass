use maud::{html, Markup, PreEscaped, DOCTYPE};

use crate::platform::module::{ModuleDescriptor, ModuleRegistry};

pub const THEMES: &[(&str, &str)] = &[
    ("abyss", "Abyss"),
    ("night", "Night"),
    ("business", "Business"),
    ("nord", "Nord"),
    ("emerald", "Emerald"),
    ("cupcake", "Cupcake"),
];

pub fn theme_select(select_id: &str, extra_cls: &str, width_cls: &str) -> Markup {
    let cls = if extra_cls.is_empty() {
        format!("select select-sm {width_cls}")
    } else {
        format!("select select-sm {width_cls} {extra_cls}")
    };
    let onchange = "document.documentElement.setAttribute('data-theme', this.value); \
        localStorage.setItem('cashcompass-theme', this.value); \
        document.querySelectorAll('[data-theme-picker]').forEach((el) => { el.value = this.value; });";

    html! {
        select id=(select_id) class=(cls) onchange=(onchange) data-theme-picker="true" {
            @for (value, label) in THEMES {
                option value=(value) { (label) }
            }
        }
    }
}

pub fn module_switcher(
    registry: &ModuleRegistry,
    active_module: Option<&ModuleDescriptor>,
    active_nav: &str,
) -> Markup {
    let current_label = active_module.map(|m| m.name).unwrap_or("Modules");

    let home_cls = if active_module.is_none() && active_nav == "hub" {
        "py-2 px-3 rounded-lg text-sm bg-primary/10 text-primary font-semibold"
    } else {
        "py-2 px-3 rounded-lg text-sm text-base-content/75 hover:text-base-content hover:bg-base-200/70"
    };

    let settings_cls = if active_module.is_none() && active_nav == "hub-settings" {
        "py-2 px-3 rounded-lg text-sm bg-primary/10 text-primary font-semibold"
    } else {
        "py-2 px-3 rounded-lg text-sm text-base-content/75 hover:text-base-content hover:bg-base-200/70"
    };

    html! {
        details id="module-switcher" data-testid="module-switcher" class="dropdown" {
            summary
                data-testid="module-switcher-trigger"
                class="btn btn-ghost btn-sm h-8 min-h-0 gap-1.5 px-2.5 font-medium text-base-content list-none"
            {
                span class="truncate max-w-32 sm:max-w-none" { (current_label) }
                span class="text-xs opacity-60" aria-hidden="true" { "▾" }
            }
            ul
                data-testid="module-switcher-menu"
                class="dropdown-content menu bg-base-100 border border-base-300/80 rounded-xl z-50 mt-2 w-64 p-2 shadow-xl"
            {
                @for mod_desc in registry.modules() {
                    @let is_current = active_module.is_some_and(|m| m.id == mod_desc.id);
                    @let item_cls = if is_current {
                        "flex items-start justify-between gap-2 py-2 px-3 rounded-lg bg-primary/10 text-primary font-semibold"
                    } else {
                        "flex items-start justify-between gap-2 py-2 px-3 rounded-lg text-base-content hover:bg-base-200/70"
                    };
                    li {
                        a href=(mod_desc.entry_path) data-module-link=(mod_desc.id) class=(item_cls) {
                            div class="flex flex-col gap-0.5" {
                                span class="text-sm font-medium leading-tight" { (mod_desc.name) }
                                span class="text-xs cc-muted font-normal leading-snug" { (mod_desc.description) }
                            }
                            @if is_current {
                                span class="badge badge-primary badge-xs shrink-0 mt-0.5" { "Current" }
                            }
                        }
                    }
                }
                li class="my-1 border-t border-base-300/60 pointer-events-none" {}
                li {
                    a href="/" data-testid="module-switcher-home" class=(home_cls) { "All Modules" }
                }
                li {
                    a href="/settings" data-testid="module-switcher-settings" class=(settings_cls) { "Global Settings" }
                }
            }
        }
    }
}

fn settings_gear_icon() -> PreEscaped<&'static str> {
    PreEscaped(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round" class="w-4 h-4" aria-hidden="true"><circle cx="12" cy="12" r="3"></circle><path d="M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 1 1-2.83 2.83l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 1 1-4 0v-.09A1.65 1.65 0 0 0 9 19.4a1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 1 1-2.83-2.83l.06-.06a1.65 1.65 0 0 0 .33-1.82 1.65 1.65 0 0 0-1.51-1H3a2 2 0 1 1 0-4h.09A1.65 1.65 0 0 0 4.6 9a1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 1 1 2.83-2.83l.06.06a1.65 1.65 0 0 0 1.82.33H9a1.65 1.65 0 0 0 1-1.51V3a2 2 0 1 1 4 0v.09a1.65 1.65 0 0 0 1 1.51 1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 1 1 2.83 2.83l-.06.06a1.65 1.65 0 0 0-.33 1.82V9a1.65 1.65 0 0 0 1.51 1H21a2 2 0 1 1 0 4h-.09a1.65 1.65 0 0 0-1.51 1z"></path></svg>"#,
    )
}

pub fn nav_bar(
    registry: &ModuleRegistry,
    active_module: Option<&ModuleDescriptor>,
    active_nav: &str,
) -> Markup {
    let nav_items = active_module.map(|m| m.nav_items.as_slice()).unwrap_or(&[]);
    let hub_settings_active = active_module.is_none() && active_nav == "hub-settings";
    let hub_settings_btn_cls = if hub_settings_active {
        "btn btn-ghost btn-sm btn-square text-primary"
    } else {
        "btn btn-ghost btn-sm btn-square text-base-content/70 hover:text-base-content"
    };
    let mobile_settings_cls = if hub_settings_active {
        "text-primary font-semibold"
    } else {
        "text-base-content/70"
    };

    html! {
        nav class="fixed top-0 left-0 right-0 z-50 border-b border-base-300/60 bg-base-100/85 backdrop-blur" {
            div class="mx-auto flex max-w-7xl items-center justify-between px-6 h-16 gap-4" {
                div class="flex items-center gap-2 shrink-0" {
                    a
                        href="/"
                        class="text-sm font-semibold text-base-content tracking-wide hover:text-primary transition-colors whitespace-nowrap"
                    {
                        (registry.hub_name)
                    }
                    span class="text-base-content/35 select-none" aria-hidden="true" { "/" }
                    (module_switcher(registry, active_module, active_nav))
                }
                @if !nav_items.is_empty() {
                    div data-testid="module-nav-links" class="hidden lg:flex items-center gap-4 text-sm" {
                        @for item in nav_items {
                            @let cls = if active_nav == item.id {
                                "text-primary font-semibold"
                            } else {
                                "text-base-content/70 hover:text-base-content"
                            };
                            a href=(item.href) class=(cls) { (item.label) }
                        }
                    }
                } @else {
                    div class="hidden lg:flex flex-1" {}
                }
                div class="hidden lg:flex items-center gap-2 shrink-0" {
                    a
                        href="/settings"
                        aria-label="Global Settings"
                        title="Global Settings"
                        data-testid="hub-settings-link"
                        class=(hub_settings_btn_cls)
                    {
                        (settings_gear_icon())
                    }
                }
                button
                    type="button"
                    class="btn btn-ghost btn-sm lg:hidden text-xl"
                    onclick="document.getElementById('mobile-nav').classList.toggle('hidden')"
                    aria-label="Toggle navigation"
                {
                    "☰"
                }
            }
            div
                id="mobile-nav"
                class="hidden lg:hidden cc-glass border-t border-base-300/60 px-6 py-4 flex flex-col gap-3 text-sm"
            {
                @for item in nav_items {
                    @let cls = if active_nav == item.id {
                        "text-primary font-semibold"
                    } else {
                        "text-base-content/70"
                    };
                    a href=(item.href) class=(cls) { (item.label) }
                }
                @if !nav_items.is_empty() {
                    div class="border-t border-base-300/60 my-1" {}
                }
                a
                    href="/settings"
                    data-testid="mobile-hub-settings-link"
                    class=(mobile_settings_cls)
                {
                    "Global Settings"
                }
            }
        }
    }
}

pub fn page_layout(
    registry: &ModuleRegistry,
    active_module: Option<&ModuleDescriptor>,
    active_nav: &str,
    content: Markup,
    title: Option<&str>,
) -> Markup {
    let page_title = match title {
        Some(t) => t.to_string(),
        None => match active_module {
            Some(m) => format!("{} · {}", m.name, registry.hub_name),
            None => registry.hub_name.clone(),
        },
    };

    let active_module_id = active_module.map(|m| m.id).unwrap_or("hub");
    let theme_init_script = PreEscaped(
        r#"(() => { const theme = localStorage.getItem("cashcompass-theme") || "abyss"; document.documentElement.setAttribute("data-theme", theme); })();"#,
    );

    html! {
        (DOCTYPE)
        html lang="en" {
            head {
                meta charset="utf-8";
                meta name="viewport" content="width=device-width, initial-scale=1";
                title { (page_title) }
                link rel="stylesheet" href="https://cdn.jsdelivr.net/npm/daisyui@5" type="text/css";
                link rel="stylesheet" href="https://cdn.jsdelivr.net/npm/daisyui@5/themes.css" type="text/css";
                script { (theme_init_script) }
                script src="https://cdn.jsdelivr.net/npm/@tailwindcss/browser@4" {}
                script src="https://unpkg.com/htmx.org@2.0.7" {}
                script src="/static/forms.js" defer {}
                script src="/static/hub.js" defer {}
                link rel="stylesheet" href="/static/app.css";
                @if let Some(m) = active_module {
                    @for style in &m.styles {
                        link rel="stylesheet" href=(registry.static_url(m, style));
                    }
                }
            }
            body {
                @if let Some(m) = active_module {
                    @for script_name in &m.scripts {
                        script src=(registry.static_url(m, script_name)) defer {}
                    }
                }
                (nav_bar(registry, active_module, active_nav))
                main
                    data-active-module=(active_module_id)
                    class="mx-auto flex w-full max-w-7xl flex-col gap-10 px-6 pt-24 pb-12"
                {
                    (content)
                }
            }
        }
    }
}

pub fn crud_page_layout(header: Markup, form_content: Markup, list_content: Markup) -> Markup {
    html! {
        (header)
        div class="cc-crud-layout" {
            section class="cc-crud-sidebar" { (form_content) }
            section class="cc-crud-main" { (list_content) }
        }
    }
}
