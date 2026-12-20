from __future__ import annotations

import tempfile
import unittest
from pathlib import Path

from fasthtml.common import fast_app
from starlette.testclient import TestClient

from src.modules.finance.module import create_finance_module
from src.modules.finance.repository.account import AccountRepository
from src.modules.finance.repository.annual_income import AnnualIncomeRepository
from src.modules.finance.repository.budget import BudgetRepository
from src.modules.finance.repository.category import CategoryRepository
from src.modules.finance.repository.transaction import TransactionRepository
from src.modules.finance.services.backup import BackupService
from src.modules.scratchpad.module import create_scratchpad_module
from src.modules.scratchpad.repository import ScratchpadRepository
from src.modules.scratchpad.service import ScratchpadService
from src.platform.db import Database
from src.platform.dev import register_dev_routes
from src.platform.hub import register_hub_routes
from src.platform.layout import page_layout
from src.platform.module import ModuleContext, ModuleRegistry
from src.platform.settings import register_settings_routes


class PlatformAndScratchpadTests(unittest.TestCase):
    def setUp(self):
        self.tmpdir = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmpdir.cleanup)
        self.db_path = Path(self.tmpdir.name) / "cashcompass.db"
        self.db = Database(str(self.db_path))
        self.addCleanup(self.db.conn.close)

        self.finance = create_finance_module()
        self.scratchpad = create_scratchpad_module()

        self.db.run_migrations(self.finance.migrations_dir, namespace=self.finance.migration_namespace)
        self.finance.seed(self.db)
        self.db.run_migrations(self.scratchpad.migrations_dir, namespace=self.scratchpad.migration_namespace)

    def test_module_migrations_preserve_legacy_finance_versions_and_namespace_new_modules(self):
        versions = {
            row[0]
            for row in self.db.execute("SELECT version FROM schema_migrations").fetchall()
        }
        self.assertIn("0001-initial", versions)
        self.assertIn("0006-budget-plans", versions)
        self.assertIn("scratchpad:0001-initial", versions)

        # Re-running migrations on an already-upgraded DB must be idempotent.
        self.db.run_migrations(self.finance.migrations_dir, namespace=self.finance.migration_namespace)
        self.db.run_migrations(self.scratchpad.migrations_dir, namespace=self.scratchpad.migration_namespace)

    def test_scratchpad_service_persists_multiline_and_empty_notes(self):
        svc = ScratchpadService(ScratchpadRepository(self.db))
        self.assertEqual(svc.get().content, "")

        saved = svc.save("  First line\n\nSecond line  ")
        self.assertEqual(saved.content, "  First line\n\nSecond line  ")
        self.assertEqual(svc.get().content, "  First line\n\nSecond line  ")

        cleared = svc.save("")
        self.assertEqual(cleared.content, "")
        self.assertEqual(svc.get().content, "")

    def test_finance_backup_restore_leaves_scratchpad_untouched(self):
        scratchpad_svc = ScratchpadService(ScratchpadRepository(self.db))
        scratchpad_svc.save("Keep this note safe across finance restores")

        backup_svc = BackupService(
            self.db,
            AccountRepository(self.db),
            CategoryRepository(self.db),
            TransactionRepository(self.db),
            AnnualIncomeRepository(self.db),
            BudgetRepository(self.db),
        )
        payload = backup_svc.export_backup()
        backup_svc.restore_backup(payload)

        self.assertEqual(scratchpad_svc.get().content, "Keep this note safe across finance restores")

    def test_module_routing_asset_isolation_and_dev_reset(self):
        app, rt = fast_app(secret_key="test", pico=False, htmx=False)
        registry = ModuleRegistry(hub_name="Cash Compass")
        for mod in (self.finance, self.scratchpad):
            registry.add(mod)
            ctx = ModuleContext(
                app=app,
                rt=rt,
                db=self.db,
                dev_mode=True,
                registry=registry,
                module=mod,
                prioritize_literal_route=lambda _path: None,
                _page_renderer=page_layout,
            )
            mod.register(ctx)
        register_hub_routes(rt, registry)
        register_settings_routes(rt, registry)
        register_dev_routes(rt, self.db, registry, True)

        with TestClient(app) as client:
            hub = client.get("/")
            self.assertEqual(hub.status_code, 200)
            self.assertIn("hub-module-card-finance", hub.text)
            self.assertIn("hub-module-card-scratchpad", hub.text)
            self.assertNotIn("finance.css", hub.text)
            self.assertNotIn("scratchpad.js", hub.text)
            self.assertNotIn('id="theme-picker"', hub.text)

            global_settings = client.get("/settings")
            self.assertEqual(global_settings.status_code, 200)
            self.assertIn('id="hub-theme-picker"', global_settings.text)
            self.assertNotIn("finance.css", global_settings.text)
            self.assertNotIn('data-testid="module-nav-links"', global_settings.text)

            fin = client.get("/finance/dashboard")
            self.assertEqual(fin.status_code, 200)
            self.assertIn("/static/modules/finance/finance.css", fin.text)
            self.assertNotIn("scratchpad.js", fin.text)

            sp = client.get("/scratchpad")
            self.assertEqual(sp.status_code, 200)
            self.assertIn("/static/modules/scratchpad/scratchpad.js", sp.text)
            self.assertNotIn("finance.css", sp.text)
            self.assertNotIn("/finance/accounts", sp.text)
            self.assertNotIn('data-testid="module-nav-links"', sp.text)

            # Legacy Finance GET redirect preserves query params.
            redir = client.get("/transactions?account_type=net_worth", follow_redirects=False)
            self.assertEqual(redir.status_code, 302)
            self.assertEqual(redir.headers["location"], "/finance/transactions?account_type=net_worth")

            # PUT saves note and /dev/reset clears it across modules.
            put_resp = client.put("/scratchpad", data={"content": "hello world"})
            self.assertEqual(put_resp.status_code, 200)
            self.assertIn("hello world", client.get("/scratchpad").text)

            reset_resp = client.post("/dev/reset")
            self.assertEqual(reset_resp.status_code, 200)
            self.assertNotIn("hello world", client.get("/scratchpad").text)
