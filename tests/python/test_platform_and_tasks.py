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
from src.modules.tasks.module import create_tasks_module
from src.modules.tasks.repository import TasksRepository
from src.modules.tasks.service import TasksService
from src.platform.db import Database
from src.platform.dev import register_dev_routes
from src.platform.hub import register_hub_routes
from src.platform.layout import page_layout
from src.platform.module import ModuleContext, ModuleRegistry
from src.platform.settings import register_settings_routes


class PlatformAndTasksTests(unittest.TestCase):
    def setUp(self):
        self.tmpdir = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmpdir.cleanup)
        self.db_path = Path(self.tmpdir.name) / "cashcompass.db"
        self.db = Database(str(self.db_path))
        self.addCleanup(self.db.conn.close)

        self.finance = create_finance_module()
        self.tasks = create_tasks_module()

        self.db.run_migrations(self.finance.migrations_dir, namespace=self.finance.migration_namespace)
        self.finance.seed(self.db)
        self.db.run_migrations(self.tasks.migrations_dir, namespace=self.tasks.migration_namespace)
        self.tasks.seed(self.db)

    def test_module_migrations_preserve_legacy_finance_versions_and_namespace_tasks(self):
        versions = {
            row[0]
            for row in self.db.execute("SELECT version FROM schema_migrations").fetchall()
        }
        self.assertIn("0001-initial", versions)
        self.assertIn("0006-budget-plans", versions)
        self.assertIn("tasks:0001-initial", versions)

        # Re-running migrations on an already-upgraded DB must be idempotent.
        self.db.run_migrations(self.finance.migrations_dir, namespace=self.finance.migration_namespace)
        self.db.run_migrations(self.tasks.migrations_dir, namespace=self.tasks.migration_namespace)

    def test_legacy_scratchpad_note_is_migrated_into_tasks_scratchpad(self):
        tmpdir = tempfile.TemporaryDirectory()
        self.addCleanup(tmpdir.cleanup)
        legacy_db = Database(str(Path(tmpdir.name) / "legacy.db"))
        self.addCleanup(legacy_db.conn.close)

        legacy_db.execute(
            """
            CREATE TABLE scratchpad_notes (
                id INTEGER PRIMARY KEY CHECK (id = 1),
                content TEXT NOT NULL DEFAULT '',
                updated_at TEXT NOT NULL DEFAULT (datetime('now'))
            )
            """
        )
        legacy_db.execute("INSERT INTO scratchpad_notes (id, content) VALUES (1, 'Carry over note')")
        legacy_db.commit()

        legacy_db.run_migrations(self.tasks.migrations_dir, namespace=self.tasks.migration_namespace)
        self.tasks.seed(legacy_db)

        svc = TasksService(TasksRepository(legacy_db))
        self.assertEqual(svc.get_scratchpad().content, "Carry over note")

    def test_finance_backup_restore_leaves_tasks_and_scratchpad_untouched(self):
        tasks_svc = TasksService(TasksRepository(self.db))
        tasks_svc.save_scratchpad("Keep this note safe across finance restores", force=True)
        groceries = tasks_svc.create_list("Groceries")
        tasks_svc.create_task(list_id=groceries.id, title="Buy oat milk")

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

        self.assertEqual(
            tasks_svc.get_scratchpad().content,
            "Keep this note safe across finance restores",
        )
        lists = tasks_svc.get_lists()
        self.assertTrue(any(lst.name == "Groceries" for lst in lists))
        items = tasks_svc.get_tasks_for_list(groceries.id)
        self.assertEqual([t.title for t in items], ["Buy oat milk"])

    def test_module_routing_asset_isolation_and_dev_reset(self):
        app, rt = fast_app(secret_key="test", pico=False, htmx=False)
        registry = ModuleRegistry(hub_name="Cash Compass")
        for mod in (self.finance, self.tasks):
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
            self.assertIn("hub-module-card-tasks", hub.text)
            self.assertNotIn("finance.css", hub.text)
            self.assertNotIn("tasks.js", hub.text)

            fin = client.get("/finance/dashboard")
            self.assertEqual(fin.status_code, 200)
            self.assertIn("/static/modules/finance/finance.css", fin.text)
            self.assertNotIn("tasks.js", fin.text)

            tasks_resp = client.get("/tasks")
            self.assertEqual(tasks_resp.status_code, 200)
            self.assertIn("/static/modules/tasks/tasks.css", tasks_resp.text)
            self.assertIn("/static/modules/tasks/tasks.js", tasks_resp.text)
            self.assertNotIn("finance.css", tasks_resp.text)
            self.assertNotIn("/finance/accounts", tasks_resp.text)
            self.assertNotIn('data-testid="module-nav-links"', tasks_resp.text)

            # Legacy /scratchpad redirects to /tasks?scratchpad=open
            sp_redir = client.get("/scratchpad", follow_redirects=False)
            self.assertEqual(sp_redir.status_code, 302)
            self.assertEqual(sp_redir.headers["location"], "/tasks?scratchpad=open")

            # Legacy Finance GET redirect preserves query params.
            redir = client.get("/transactions?account_type=net_worth", follow_redirects=False)
            self.assertEqual(redir.status_code, 302)
            self.assertEqual(redir.headers["location"], "/finance/transactions?account_type=net_worth")

            # PUT saves scratchpad note & POST creates task; /dev/reset clears both.
            put_resp = client.put(
                "/tasks/scratchpad",
                data={"content": "hello world", "expected_version": "1"},
            )
            self.assertEqual(put_resp.status_code, 200)
            self.assertIn("hello world", client.get("/tasks").text)

            reset_resp = client.post("/dev/reset")
            self.assertEqual(reset_resp.status_code, 200)
            self.assertNotIn("hello world", client.get("/tasks").text)
            self.assertIn("My Tasks", client.get("/tasks").text)
