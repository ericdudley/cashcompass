from __future__ import annotations

from fasthtml.common import *

from src.platform.layout import page_layout
from src.platform.module import Module, ModuleRegistry


def _module_card(module: Module):
    nav_preview = (
        Div(
            *[
                Span(item.label, cls="badge badge-ghost badge-sm text-xs")
                for item in module.nav_items[:4]
            ],
            *(
                [Span(f"+{len(module.nav_items) - 4} more", cls="badge badge-ghost badge-sm text-xs opacity-70")]
                if len(module.nav_items) > 4
                else []
            ),
            cls="flex flex-wrap gap-1.5 pt-2",
        )
        if module.nav_items
        else Div(
            Span("Single view", cls="badge badge-ghost badge-sm text-xs"),
            cls="flex flex-wrap gap-1.5 pt-2",
        )
    )

    return A(
        Article(
            Div(
                Div(
                    H2(module.name, cls="text-xl font-semibold text-base-content group-hover:text-primary transition-colors"),
                    Span(module.badge, cls="badge badge-primary badge-outline badge-sm") if module.badge else "",
                    cls="flex items-center justify-between gap-2",
                ),
                P(module.description, cls="text-sm cc-muted leading-relaxed"),
                nav_preview,
                cls="flex flex-col gap-2.5",
            ),
            Div(
                Span(f"Open {module.name}", cls="text-sm font-medium text-primary"),
                Span("→", cls="text-primary transition-transform group-hover:translate-x-0.5", aria_hidden="true"),
                cls="flex items-center gap-1.5 pt-4 border-t border-base-300/60 mt-auto",
            ),
            cls="cc-glass rounded-2xl p-6 flex flex-col gap-5 h-full transition-all hover:border-primary/40 hover:-translate-y-0.5",
        ),
        href=module.entry_path,
        data_testid=f"hub-module-card-{module.id}",
        cls="group block h-full",
    )


def hub_home_page(registry: ModuleRegistry):
    return (
        Header(
            P("Personal Hub", cls="text-xs font-semibold uppercase tracking-[0.2em] text-primary"),
            H1(registry.hub_name, cls="cc-page-title text-4xl font-semibold text-base-content"),
            P(
                "Choose a module to jump into an isolated workspace.",
                cls="text-sm cc-muted max-w-2xl",
            ),
            cls="space-y-2",
        ),
        Section(
            *[_module_card(mod) for mod in registry.modules],
            data_testid="hub-module-grid",
            cls="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-3 gap-6",
        ),
    )


def register_hub_routes(rt, registry: ModuleRegistry):
    @rt("/", methods=["GET"])
    def get_hub_home():
        return page_layout(registry, None, "hub", *hub_home_page(registry))
