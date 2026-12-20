from __future__ import annotations

import tempfile
import unittest
from datetime import date
from pathlib import Path

from fasthtml.common import fast_app
from starlette.testclient import TestClient

from src.modules.tasks.models import (
    DEFAULT_LIST_NAME,
    TaskValidationError,
    VersionConflictError,
)
from src.modules.tasks.module import create_tasks_module
from src.modules.tasks.recurrence import format_recurrence, next_occurrence_date
from src.modules.tasks.repository import TasksRepository
from src.modules.tasks.service import TasksService
from src.platform.db import Database
from src.platform.layout import page_layout
from src.platform.module import ModuleContext, ModuleRegistry


class RecurrenceTests(unittest.TestCase):
    def test_daily_and_interval(self):
        today = date(2026, 4, 10)
        self.assertEqual(next_occurrence_date("2026-04-10", "daily", 1, today), "2026-04-11")
        self.assertEqual(next_occurrence_date("2026-04-10", "daily", 3, today), "2026-04-13")
        # Overdue by 5 days with every-2-days cadence: 5 -> 7 -> 9 -> 11
        self.assertEqual(next_occurrence_date("2026-04-05", "daily", 2, today), "2026-04-11")

    def test_weekly_preserves_weekday_when_overdue(self):
        # Due Monday 2026-03-30, completed Friday 2026-04-10 -> next Monday 2026-04-13
        today = date(2026, 4, 10)
        self.assertEqual(next_occurrence_date("2026-03-30", "weekly", 1, today), "2026-04-13")
        # Bi-weekly from 2026-03-30: +2w = 2026-04-13
        self.assertEqual(next_occurrence_date("2026-03-30", "weekly", 2, today), "2026-04-13")

    def test_monthly_clamps_month_end_without_drifting(self):
        # Jan 31 -> Feb 28 (2026 is non-leap)
        self.assertEqual(
            next_occurrence_date("2026-01-31", "monthly", 1, date(2026, 1, 31)),
            "2026-02-28",
        )
        # Overdue Jan 31 completed on March 5 -> skips Feb 28 and lands on Mar 31 (not Mar 28!)
        self.assertEqual(
            next_occurrence_date("2026-01-31", "monthly", 1, date(2026, 3, 5)),
            "2026-03-31",
        )
        # Leap year Feb 29 -> 2025-02-28
        self.assertEqual(
            next_occurrence_date("2024-02-29", "yearly", 1, date(2024, 2, 29)),
            "2025-02-28",
        )

    def test_format_recurrence(self):
        self.assertEqual(format_recurrence("daily", 1), "Daily")
        self.assertEqual(format_recurrence("weekly", 2), "Every 2 weeks")
        self.assertEqual(format_recurrence("monthly", 3), "Every 3 months")
        self.assertEqual(format_recurrence("yearly", 1), "Yearly")
        self.assertEqual(format_recurrence(None, 1), "")


class TasksServiceTests(unittest.TestCase):
    def setUp(self):
        self.tmpdir = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmpdir.cleanup)
        self.db = Database(str(Path(self.tmpdir.name) / "tasks.db"))
        self.addCleanup(self.db.conn.close)

        self.module = create_tasks_module()
        self.db.run_migrations(self.module.migrations_dir, namespace=self.module.migration_namespace)
        self.module.seed(self.db)

        self.today = date(2026, 4, 10)
        self.repo = TasksRepository(self.db)
        self.svc = TasksService(self.repo, today_fn=lambda: self.today)

    def test_default_list_and_cannot_delete_last_list(self):
        lists = self.svc.get_lists()
        self.assertEqual(len(lists), 1)
        self.assertEqual(lists[0].name, DEFAULT_LIST_NAME)

        with self.assertRaises(TaskValidationError):
            self.svc.delete_list(lists[0].id)

        groceries = self.svc.create_list("Groceries")
        self.assertEqual(len(self.svc.get_lists()), 2)

        renamed = self.svc.update_list(
            groceries.id,
            name="Weekly Groceries",
            expected_version=groceries.version,
        )
        self.assertEqual(renamed.name, "Weekly Groceries")
        self.assertEqual(renamed.version, groceries.version + 1)

        self.svc.delete_list(groceries.id, expected_version=renamed.version)
        self.assertEqual(len(self.svc.get_lists()), 1)

    def test_task_crud_move_sort_reorder_and_completed(self):
        my_tasks = self.svc.get_lists()[0]
        maintenance = self.svc.create_list("Maintenance")

        t1 = self.svc.create_task(list_id=my_tasks.id, title="Zebra", due_date="2026-04-20")
        t2 = self.svc.create_task(list_id=my_tasks.id, title="Apple", due_date="2026-04-12")
        t3 = self.svc.create_task(list_id=my_tasks.id, title="Mango")

        # New tasks prepend at top in manual order: t3, t2, t1
        manual = self.svc.get_tasks_for_list(my_tasks.id, sort_mode="manual")
        self.assertEqual([t.id for t in manual], [t3.id, t2.id, t1.id])

        # Reorder to t1, t3, t2
        my_tasks_latest = self.svc.get_list(my_tasks.id)
        assert my_tasks_latest is not None
        self.svc.reorder_tasks(
            my_tasks.id,
            [t1.id, t3.id, t2.id],
            expected_version=my_tasks_latest.version,
        )
        reordered = self.svc.get_tasks_for_list(my_tasks.id, sort_mode="manual")
        self.assertEqual([t.id for t in reordered], [t1.id, t3.id, t2.id])

        # Sort by due_date puts undated last
        by_date = self.svc.get_tasks_for_list(my_tasks.id, sort_mode="due_date")
        self.assertEqual([t.id for t in by_date], [t2.id, t1.id, t3.id])

        # Sort by title
        by_title = self.svc.get_tasks_for_list(my_tasks.id, sort_mode="title")
        self.assertEqual([t.id for t in by_title], [t2.id, t3.id, t1.id])

        # Move t1 to Maintenance
        moved = self.svc.update_task(
            t1.id,
            list_id=maintenance.id,
            title="Zebra (moved)",
            notes="Check filter",
            due_date="2026-04-20",
            expected_version=t1.version,
        )
        self.assertEqual(moved.list_id, maintenance.id)
        self.assertEqual(len(self.svc.get_tasks_for_list(maintenance.id)), 1)
        self.assertEqual(len(self.svc.get_all_incomplete_tasks()), 3)

        # Complete t2 and clear completed
        done, spawned = self.svc.toggle_task(t2.id, expected_version=t2.version)
        self.assertTrue(done.completed)
        self.assertIsNone(spawned)
        self.assertEqual(len(self.svc.get_tasks_for_list(my_tasks.id, completed=True)), 1)

        removed = self.svc.delete_completed_in_list(my_tasks.id)
        self.assertEqual(removed, 1)
        self.assertEqual(len(self.svc.get_tasks_for_list(my_tasks.id, completed=True)), 0)

    def test_completing_recurring_task_marks_completed_and_spawns_next(self):
        my_tasks = self.svc.get_lists()[0]
        task = self.svc.create_task(
            list_id=my_tasks.id,
            title="Replace air filter",
            notes="20x25x1 MERV 11",
            due_date="2026-04-01",
            recurrence_freq="weekly",
            recurrence_interval=1,
        )

        # Today is 2026-04-10 (Friday); 2026-04-01 was Wednesday -> next Wednesday is 2026-04-15
        completed_task, spawned = self.svc.toggle_task(task.id, expected_version=task.version)
        self.assertTrue(completed_task.completed)
        self.assertIsNotNone(spawned)
        assert spawned is not None
        self.assertFalse(spawned.completed)
        self.assertEqual(spawned.title, "Replace air filter")
        self.assertEqual(spawned.notes, "20x25x1 MERV 11")
        self.assertEqual(spawned.due_date, "2026-04-15")
        self.assertEqual(spawned.recurrence_freq, "weekly")
        self.assertEqual(spawned.recurrence_interval, 1)

        # Uncompleting the completed instance does not spawn another copy
        reopened, second_spawn = self.svc.toggle_task(
            completed_task.id,
            expected_version=completed_task.version,
        )
        self.assertFalse(reopened.completed)
        self.assertIsNone(second_spawn)

    def test_optimistic_concurrency_for_scratchpad_and_tasks(self):
        # Scratchpad conflict
        initial = self.svc.get_scratchpad()
        self.assertEqual(initial.version, 1)
        saved = self.svc.save_scratchpad("Tab A edit", expected_version=1)
        self.assertEqual(saved.version, 2)

        with self.assertRaises(VersionConflictError) as ctx:
            self.svc.save_scratchpad("Tab B stale edit", expected_version=1)
        self.assertEqual(ctx.exception.current_version, 2)
        self.assertEqual(ctx.exception.current.content, "Tab A edit")

        forced = self.svc.save_scratchpad("Tab B forced", expected_version=1, force=True)
        self.assertEqual(forced.version, 3)
        self.assertEqual(forced.content, "Tab B forced")

        # Task item conflict
        my_tasks = self.svc.get_lists()[0]
        task = self.svc.create_task(list_id=my_tasks.id, title="Initial")
        updated = self.svc.update_task(
            task.id,
            title="Tab A title",
            expected_version=task.version,
        )
        self.assertEqual(updated.version, 2)

        with self.assertRaises(VersionConflictError) as t_ctx:
            self.svc.update_task(task.id, title="Tab B stale", expected_version=1)
        self.assertEqual(t_ctx.exception.current_version, 2)

        with self.assertRaises(VersionConflictError):
            self.svc.toggle_task(task.id, expected_version=1)

        with self.assertRaises(VersionConflictError):
            self.svc.delete_task(task.id, expected_version=1)

        forced_task = self.svc.update_task(
            task.id,
            title="Tab B forced",
            expected_version=1,
            force=True,
        )
        self.assertEqual(forced_task.version, 3)
        self.assertEqual(forced_task.title, "Tab B forced")


class TasksRouteConflictTests(unittest.TestCase):
    def setUp(self):
        self.tmpdir = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmpdir.cleanup)
        self.db = Database(str(Path(self.tmpdir.name) / "routes.db"))
        self.addCleanup(self.db.conn.close)

        self.module = create_tasks_module()
        self.db.run_migrations(self.module.migrations_dir, namespace=self.module.migration_namespace)
        self.module.seed(self.db)

        app, rt = fast_app(secret_key="test", pico=False, htmx=False)
        registry = ModuleRegistry(hub_name="Cash Compass")
        registry.add(self.module)
        ctx = ModuleContext(
            app=app,
            rt=rt,
            db=self.db,
            dev_mode=True,
            registry=registry,
            module=self.module,
            prioritize_literal_route=lambda _path: None,
            _page_renderer=page_layout,
        )
        self.module.register(ctx)
        self.client = TestClient(app)
        self.svc = TasksService(TasksRepository(self.db))

    def test_scratchpad_http_409_conflict_and_force_save(self):
        r1 = self.client.put("/tasks/scratchpad", data={"content": "v2 content", "expected_version": "1"})
        self.assertEqual(r1.status_code, 200)
        self.assertEqual(r1.json()["version"], 2)

        r2 = self.client.put("/tasks/scratchpad", data={"content": "stale content", "expected_version": "1"})
        self.assertEqual(r2.status_code, 409)
        body = r2.json()
        self.assertEqual(body["status"], "conflict")
        self.assertEqual(body["current"]["content"], "v2 content")
        self.assertEqual(body["current"]["version"], 2)

        r3 = self.client.put(
            "/tasks/scratchpad",
            data={"content": "forced content", "expected_version": "1", "force": "true"},
        )
        self.assertEqual(r3.status_code, 200)
        self.assertEqual(r3.json()["version"], 3)

    def test_task_edit_http_409_returns_conflict_inline_editor(self):
        my_tasks = self.svc.get_lists()[0]
        task = self.svc.create_task(list_id=my_tasks.id, title="Original")

        # Tab A updates to v2
        r1 = self.client.put(
            f"/tasks/items/{task.id}",
            data={
                "title": "Tab A update",
                "expected_version": "1",
                "view": "list",
                "active_list_id": my_tasks.id,
            },
        )
        self.assertEqual(r1.status_code, 200)

        # Tab B submits stale v1
        r2 = self.client.put(
            f"/tasks/items/{task.id}",
            data={
                "title": "Tab B stale",
                "expected_version": "1",
                "view": "list",
                "active_list_id": my_tasks.id,
            },
        )
        self.assertEqual(r2.status_code, 409)
        self.assertIn("task-edit-conflict", r2.text)
        self.assertIn("Tab A update", r2.text)
        self.assertIn("Tab B stale", r2.text)
