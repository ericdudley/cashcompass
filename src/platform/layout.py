from __future__ import annotations

from typing import Optional

from fasthtml.common import *

from src.platform.module import Module, ModuleRegistry

THEMES = [
    ("abyss", "Abyss"),
    ("night", "Night"),
    ("business", "Business"),
    ("nord", "Nord"),
    ("emerald", "Emerald"),
    ("cupcake", "Cupcake"),
]


def theme_select(select_id: str, extra_cls: str = "", width_cls: str = "w-36"):
    options = [Option(label, value=value) for value, label in THEMES]
    cls = f"select select-sm {width_cls}"
    if extra_cls:
        cls = f"{cls} {extra_cls}"
    return Select(
        *options,
        id=select_id,
        cls=cls,
        onchange="""
        document.documentElement.setAttribute('data-theme', this.value);
        localStorage.setItem('cashcompass-theme', this.value);
        document.querySelectorAll('[data-theme-picker]').forEach((el) => { el.value = this.value; });
        """,
        data_theme_picker="true",
    )


def module_switcher(registry: ModuleRegistry, active_module: Optional[Module], active_nav: str = ""):
    current_label = active_module.name if active_module is not None else "Modules"

    items = []
    for mod in registry.modules:
        is_current = active_module is not None and active_module.id == mod.id
        item_cls = (
            "flex items-start justify-between gap-2 py-2 px-3 rounded-lg bg-primary/10 text-primary font-semibold"
            if is_current
            else "flex items-start justify-between gap-2 py-2 px-3 rounded-lg text-base-content hover:bg-base-200/70"
        )
        items.append(
            Li(
                A(
                    Div(
                        Span(mod.name, cls="text-sm font-medium leading-tight"),
                        Span(mod.description, cls="text-xs cc-muted font-normal leading-snug"),
                        cls="flex flex-col gap-0.5",
                    ),
                    Span("Current", cls="badge badge-primary badge-xs shrink-0 mt-0.5") if is_current else "",
                    href=mod.entry_path,
                    data_module_link=mod.id,
                    cls=item_cls,
                )
            )
        )

    home_cls = (
        "py-2 px-3 rounded-lg text-sm bg-primary/10 text-primary font-semibold"
        if active_module is None and active_nav == "hub"
        else "py-2 px-3 rounded-lg text-sm text-base-content/75 hover:text-base-content hover:bg-base-200/70"
    )

    settings_cls = (
        "py-2 px-3 rounded-lg text-sm bg-primary/10 text-primary font-semibold"
        if active_module is None and active_nav == "hub-settings"
        else "py-2 px-3 rounded-lg text-sm text-base-content/75 hover:text-base-content hover:bg-base-200/70"
    )

    return Details(
        Summary(
            Span(current_label, cls="truncate max-w-32 sm:max-w-none"),
            Span("▾", cls="text-xs opacity-60", aria_hidden="true"),
            data_testid="module-switcher-trigger",
            cls="btn btn-ghost btn-sm h-8 min-h-0 gap-1.5 px-2.5 font-medium text-base-content list-none",
        ),
        Ul(
            *items,
            Li(cls="my-1 border-t border-base-300/60 pointer-events-none"),
            Li(
                A(
                    "All Modules",
                    href="/",
                    data_testid="module-switcher-home",
                    cls=home_cls,
                )
            ),
            Li(
                A(
                    "Global Settings",
                    href="/settings",
                    data_testid="module-switcher-settings",
                    cls=settings_cls,
                )
            ),
            data_testid="module-switcher-menu",
            cls="dropdown-content menu bg-base-100 border border-base-300/80 rounded-xl z-50 mt-2 w-64 p-2 shadow-xl",
        ),
        id="module-switcher",
        data_testid="module-switcher",
        cls="dropdown",
    )


def _settings_gear_icon():
    return NotStr(
        '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" '
        'stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round" '
        'class="w-4 h-4" aria-hidden="true">'
        '<circle cx="12" cy="12" r="3"></circle>'
        '<path d="M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 1 1-2.83 2.83l-.06-.06a1.65 1.65 0 0 0-1.82-.33 '
        '1.65 1.65 0 0 0-1 1.51V21a2 2 0 1 1-4 0v-.09A1.65 1.65 0 0 0 9 19.4a1.65 1.65 0 0 0-1.82.33l-.06.06'
        'a2 2 0 1 1-2.83-2.83l.06-.06a1.65 1.65 0 0 0 .33-1.82 1.65 1.65 0 0 0-1.51-1H3a2 2 0 1 1 0-4h.09'
        'A1.65 1.65 0 0 0 4.6 9a1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 1 1 2.83-2.83l.06.06a1.65 1.65 0 0 0 '
        '1.82.33H9a1.65 1.65 0 0 0 1-1.51V3a2 2 0 1 1 4 0v.09a1.65 1.65 0 0 0 1 1.51 1.65 1.65 0 0 0 1.82-.33'
        'l.06-.06a2 2 0 1 1 2.83 2.83l-.06.06a1.65 1.65 0 0 0-.33 1.82V9a1.65 1.65 0 0 0 1.51 1H21a2 2 0 1 1 '
        '0 4h-.09a1.65 1.65 0 0 0-1.51 1z"></path></svg>'
    )


def nav_bar(registry: ModuleRegistry, active_module: Optional[Module], active_nav: str):
    nav_items = active_module.nav_items if active_module is not None else ()

    def link(href: str, name: str, label: str):
        cls = (
            "text-primary font-semibold"
            if active_nav == name
            else "text-base-content/70 hover:text-base-content"
        )
        return A(label, href=href, cls=cls)

    def mobile_link(href: str, name: str, label: str):
        cls = "text-primary font-semibold" if active_nav == name else "text-base-content/70"
        return A(label, href=href, cls=cls)

    desktop_links = (
        Div(
            *[link(item.href, item.id, item.label) for item in nav_items],
            data_testid="module-nav-links",
            cls="hidden lg:flex items-center gap-4 text-sm",
        )
        if nav_items
        else Div(cls="hidden lg:flex flex-1")
    )

    hub_settings_active = active_module is None and active_nav == "hub-settings"
    hub_settings_btn_cls = (
        "btn btn-ghost btn-sm btn-square text-primary"
        if hub_settings_active
        else "btn btn-ghost btn-sm btn-square text-base-content/70 hover:text-base-content"
    )

    mobile_nav_children = [mobile_link(item.href, item.id, item.label) for item in nav_items]
    if nav_items:
        mobile_nav_children.append(Div(cls="border-t border-base-300/60 my-1"))
    mobile_nav_children.append(
        A(
            "Global Settings",
            href="/settings",
            data_testid="mobile-hub-settings-link",
            cls="text-primary font-semibold" if hub_settings_active else "text-base-content/70",
        )
    )

    return Nav(
        Div(
            Div(
                A(
                    registry.hub_name,
                    href="/",
                    cls="text-sm font-semibold text-base-content tracking-wide hover:text-primary transition-colors whitespace-nowrap",
                ),
                Span("/", cls="text-base-content/35 select-none", aria_hidden="true"),
                module_switcher(registry, active_module, active_nav),
                cls="flex items-center gap-2 shrink-0",
            ),
            desktop_links,
            Div(
                A(
                    _settings_gear_icon(),
                    href="/settings",
                    aria_label="Global Settings",
                    title="Global Settings",
                    data_testid="hub-settings-link",
                    cls=hub_settings_btn_cls,
                ),
                cls="hidden lg:flex items-center gap-2 shrink-0",
            ),
            Button(
                "☰",
                cls="btn btn-ghost btn-sm lg:hidden text-xl",
                onclick="document.getElementById('mobile-nav').classList.toggle('hidden')",
                aria_label="Toggle navigation",
            ),
            cls="mx-auto flex max-w-7xl items-center justify-between px-6 h-16 gap-4",
        ),
        Div(
            *mobile_nav_children,
            id="mobile-nav",
            cls="hidden lg:hidden cc-glass border-t border-base-300/60 px-6 py-4 flex flex-col gap-3 text-sm",
        ),
        cls="fixed top-0 left-0 right-0 z-50 border-b border-base-300/60 bg-base-100/85 backdrop-blur",
    )


def page_layout(
    registry: ModuleRegistry,
    active_module: Optional[Module],
    active_nav: str,
    *content,
    title: Optional[str] = None,
):
    page_title = title or (
        f"{active_module.name} · {registry.hub_name}" if active_module is not None else registry.hub_name
    )
    head_assets = [Title(page_title)]
    body_scripts = []

    if active_module is not None:
        for style in active_module.styles:
            head_assets.append(
                Link(rel="stylesheet", href=registry.static_url(active_module, style))
            )
        for script in active_module.scripts:
            body_scripts.append(
                Script(src=registry.static_url(active_module, script), defer=True)
            )

    return (
        *head_assets,
        *body_scripts,
        nav_bar(registry, active_module, active_nav),
        Main(
            *content,
            data_active_module=active_module.id if active_module is not None else "hub",
            cls="mx-auto flex w-full max-w-7xl flex-col gap-10 px-6 pt-24 pb-12",
        ),
    )


def crud_page_layout(header, form_content, list_content):
    return (
        header,
        Div(
            Section(
                form_content,
                cls="cc-crud-sidebar",
            ),
            Section(
                list_content,
                cls="cc-crud-main",
            ),
            cls="cc-crud-layout",
        ),
    )
