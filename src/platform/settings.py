from __future__ import annotations

from fasthtml.common import *

from src.platform.layout import page_layout, theme_select
from src.platform.module import ModuleRegistry


def hub_settings_page(registry: ModuleRegistry):
    theme_section = Section(
        Div(
            H2("Theme", cls="text-lg font-semibold text-base-content"),
            P(
                "Choose a color theme applied across Hub Home and every module.",
                cls="text-sm cc-muted",
            ),
            cls="space-y-1",
        ),
        Div(
            Label("Choose theme", fr="hub-theme-picker", cls="label-text"),
            theme_select("hub-theme-picker", width_cls="w-full sm:w-56"),
            P("Saved locally on this device.", cls="text-xs cc-subtle"),
            cls="flex flex-col gap-2",
        ),
        data_testid="hub-settings-theme-section",
        cls="cc-glass rounded-2xl p-6 space-y-4",
    )

    return (
        Header(
            P("Personal Hub", cls="text-xs font-semibold uppercase tracking-[0.2em] text-primary"),
            H1("Settings", cls="cc-page-title text-4xl font-semibold text-base-content"),
            P(
                f"Global preferences shared across {registry.hub_name}.",
                cls="text-sm cc-muted",
            ),
            cls="space-y-2",
        ),
        theme_section,
    )


def register_settings_routes(rt, registry: ModuleRegistry):
    @rt("/settings", methods=["GET"])
    def get_hub_settings():
        return page_layout(
            registry,
            None,
            "hub-settings",
            *hub_settings_page(registry),
            title=f"Settings · {registry.hub_name}",
        )
