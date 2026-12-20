from __future__ import annotations

import inspect
import os
from dataclasses import dataclass, field
from pathlib import Path
from typing import Any, Callable, Optional

from src.platform.db import Database


@dataclass(frozen=True)
class NavItem:
    id: str
    label: str
    href: str


@dataclass
class Module:
    id: str
    name: str
    description: str
    base_path: str
    entry_path: str
    register: Callable[["ModuleContext"], None]
    nav_items: tuple[NavItem, ...] = ()
    migrations_dir: Optional[Path] = None
    migration_namespace: Optional[str] = None
    static_dir: Optional[Path] = None
    styles: tuple[str, ...] = ()
    scripts: tuple[str, ...] = ()
    seed: Optional[Callable[[Database], Any]] = None
    reset: Optional[Callable[[Database], Any]] = None
    on_startup: Optional[Callable[[], Any]] = None
    on_shutdown: Optional[Callable[[], Any]] = None
    badge: str = ""


class ModuleRegistry:
    def __init__(self, hub_name: str = "Cash Compass"):
        self.hub_name = hub_name
        self._modules: list[Module] = []
        self._by_id: dict[str, Module] = {}
        self._reset_hooks: list[Callable[[Database], Any]] = []
        self._startup_hooks: list[Callable[[], Any]] = []
        self._shutdown_hooks: list[Callable[[], Any]] = []

    @property
    def modules(self) -> tuple[Module, ...]:
        return tuple(self._modules)

    def add(self, module: Module) -> Module:
        if module.id in self._by_id:
            raise ValueError(f"Module already registered: {module.id}")
        self._modules.append(module)
        self._by_id[module.id] = module
        if module.reset is not None:
            self._reset_hooks.append(module.reset)
        if module.on_startup is not None:
            self._startup_hooks.append(module.on_startup)
        if module.on_shutdown is not None:
            self._shutdown_hooks.append(module.on_shutdown)
        return module

    def get(self, module_id: str) -> Optional[Module]:
        return self._by_id.get(module_id)

    def add_reset_hook(self, fn: Callable[[Database], Any]):
        self._reset_hooks.append(fn)

    def add_startup_hook(self, fn: Callable[[], Any]):
        self._startup_hooks.append(fn)

    def add_shutdown_hook(self, fn: Callable[[], Any]):
        self._shutdown_hooks.append(fn)

    @property
    def startup_hooks(self) -> tuple[Callable[[], Any], ...]:
        return tuple(self._startup_hooks)

    @property
    def shutdown_hooks(self) -> tuple[Callable[[], Any], ...]:
        return tuple(self._shutdown_hooks)

    async def reset_all(self, db: Database):
        for hook in self._reset_hooks:
            result = hook(db)
            if inspect.isawaitable(result):
                await result

    def static_url(self, module: Module, filename: str) -> str:
        base = f"/static/modules/{module.id}/{filename}"
        if module.static_dir is None:
            return base
        file_path = module.static_dir / filename
        try:
            version = int(os.path.getmtime(file_path))
            return f"{base}?v={version}"
        except OSError:
            return base


@dataclass
class ModuleContext:
    app: Any
    rt: Any
    db: Database
    dev_mode: bool
    registry: ModuleRegistry
    module: Module
    prioritize_literal_route: Callable[[str], None]
    _page_renderer: Callable[..., Any] = field(repr=False)

    def render_page(self, active_nav: str, *content, title: Optional[str] = None):
        return self._page_renderer(
            self.registry,
            self.module,
            active_nav,
            *content,
            title=title,
        )

    def static_url(self, filename: str) -> str:
        return self.registry.static_url(self.module, filename)

    def on_reset(self, fn: Callable[[Database], Any]):
        self.registry.add_reset_hook(fn)

    def on_startup(self, fn: Callable[[], Any]):
        self.registry.add_startup_hook(fn)

    def on_shutdown(self, fn: Callable[[], Any]):
        self.registry.add_shutdown_hook(fn)
