from __future__ import annotations

from typing import Optional

from src.modules.tasks.models import (
    DEFAULT_LIST_NAME,
    ScratchpadNote,
    TaskItem,
    TaskList,
    TaskNotFoundError,
    VersionConflictError,
)
from src.platform.db import Database
from src.platform.ids import generate_uid


def _row_to_list(row) -> TaskList:
    keys = row.keys()
    return TaskList(
        id=row["id"],
        name=row["name"],
        position=row["position"],
        sort_mode=row["sort_mode"],
        version=row["version"],
        created_at=row["created_at"],
        updated_at=row["updated_at"],
        incomplete_count=row["incomplete_count"] if "incomplete_count" in keys else 0,
    )


def _row_to_task(row) -> TaskItem:
    keys = row.keys()
    return TaskItem(
        id=row["id"],
        list_id=row["list_id"],
        title=row["title"],
        notes=row["notes"],
        due_date=row["due_date"],
        recurrence_freq=row["recurrence_freq"],
        recurrence_interval=row["recurrence_interval"],
        completed=bool(row["completed"]),
        completed_at=row["completed_at"],
        position=row["position"],
        version=row["version"],
        created_at=row["created_at"],
        updated_at=row["updated_at"],
        list_name=row["list_name"] if "list_name" in keys else "",
    )


class TasksRepository:
    def __init__(self, db: Database):
        self.db = db

    # ---- Seed & Reset ----

    def ensure_defaults(self):
        # Migrate legacy scratchpad_notes content once if tasks_scratchpad is pristine.
        self.db.execute(
            "INSERT OR IGNORE INTO tasks_scratchpad (id, content, version) VALUES (1, '', 1)"
        )
        legacy_table = self.db.execute(
            "SELECT name FROM sqlite_master WHERE type='table' AND name='scratchpad_notes'"
        ).fetchone()
        if legacy_table is not None:
            current = self.db.execute(
                "SELECT content, version FROM tasks_scratchpad WHERE id = 1"
            ).fetchone()
            if current is not None and current["content"] == "" and current["version"] == 1:
                legacy = self.db.execute(
                    "SELECT content FROM scratchpad_notes WHERE id = 1"
                ).fetchone()
                if legacy is not None and legacy["content"]:
                    self.db.execute(
                        "UPDATE tasks_scratchpad SET content = ?, updated_at = datetime('now') WHERE id = 1",
                        [legacy["content"]],
                    )

        count = self.db.execute("SELECT COUNT(1) FROM tasks_lists").fetchone()[0]
        if count == 0:
            self.db.execute(
                """
                INSERT INTO tasks_lists (id, name, position, sort_mode, version)
                VALUES (?, ?, 0, 'manual', 1)
                """,
                [generate_uid("tlist"), DEFAULT_LIST_NAME],
            )
        self.db.commit()

    def reset(self):
        self.db.execute("DELETE FROM tasks_items")
        self.db.execute("DELETE FROM tasks_lists")
        self.db.execute(
            """
            INSERT INTO tasks_scratchpad (id, content, version, updated_at)
            VALUES (1, '', 1, datetime('now'))
            ON CONFLICT(id) DO UPDATE SET
                content = '',
                version = 1,
                updated_at = datetime('now')
            """
        )
        self.db.execute(
            """
            INSERT INTO tasks_lists (id, name, position, sort_mode, version)
            VALUES (?, ?, 0, 'manual', 1)
            """,
            [generate_uid("tlist"), DEFAULT_LIST_NAME],
        )
        self.db.commit()

    # ---- Scratchpad ----

    def get_scratchpad(self) -> ScratchpadNote:
        row = self.db.execute(
            "SELECT content, version, updated_at FROM tasks_scratchpad WHERE id = 1"
        ).fetchone()
        if row is None:
            self.db.execute(
                "INSERT OR IGNORE INTO tasks_scratchpad (id, content, version) VALUES (1, '', 1)"
            )
            self.db.commit()
            row = self.db.execute(
                "SELECT content, version, updated_at FROM tasks_scratchpad WHERE id = 1"
            ).fetchone()
        return ScratchpadNote(
            content=row["content"],
            version=row["version"],
            updated_at=row["updated_at"],
        )

    def save_scratchpad(
        self,
        content: str,
        expected_version: Optional[int] = None,
        force: bool = False,
    ) -> ScratchpadNote:
        current = self.get_scratchpad()
        if force or expected_version is None:
            self.db.execute(
                """
                UPDATE tasks_scratchpad
                SET content = ?, version = version + 1, updated_at = datetime('now')
                WHERE id = 1
                """,
                [content],
            )
            self.db.commit()
            return self.get_scratchpad()

        cur = self.db.execute(
            """
            UPDATE tasks_scratchpad
            SET content = ?, version = version + 1, updated_at = datetime('now')
            WHERE id = 1 AND version = ?
            """,
            [content, expected_version],
        )
        if cur.rowcount == 0:
            latest = self.get_scratchpad()
            raise VersionConflictError(
                entity_type="scratchpad",
                entity_id="1",
                expected_version=expected_version,
                current_version=latest.version,
                current=latest,
            )
        self.db.commit()
        return self.get_scratchpad()

    # ---- Lists ----

    def get_lists(self) -> list[TaskList]:
        rows = self.db.execute(
            """
            SELECT l.*,
                   (SELECT COUNT(1) FROM tasks_items t WHERE t.list_id = l.id AND t.completed = 0) AS incomplete_count
            FROM tasks_lists l
            ORDER BY l.position ASC, l.created_at ASC
            """
        ).fetchall()
        return [_row_to_list(r) for r in rows]

    def get_list(self, list_id: str) -> Optional[TaskList]:
        row = self.db.execute(
            """
            SELECT l.*,
                   (SELECT COUNT(1) FROM tasks_items t WHERE t.list_id = l.id AND t.completed = 0) AS incomplete_count
            FROM tasks_lists l
            WHERE l.id = ?
            """,
            [list_id],
        ).fetchone()
        return _row_to_list(row) if row is not None else None

    def create_list(self, name: str) -> TaskList:
        max_pos = self.db.execute(
            "SELECT COALESCE(MAX(position), -1) FROM tasks_lists"
        ).fetchone()[0]
        list_id = generate_uid("tlist")
        self.db.execute(
            """
            INSERT INTO tasks_lists (id, name, position, sort_mode, version)
            VALUES (?, ?, ?, 'manual', 1)
            """,
            [list_id, name, max_pos + 1],
        )
        self.db.commit()
        created = self.get_list(list_id)
        assert created is not None
        return created

    def update_list(
        self,
        list_id: str,
        *,
        name: Optional[str] = None,
        sort_mode: Optional[str] = None,
        expected_version: Optional[int] = None,
        force: bool = False,
    ) -> TaskList:
        existing = self.get_list(list_id)
        if existing is None:
            raise TaskNotFoundError(f"Task list not found: {list_id}")

        new_name = name if name is not None else existing.name
        new_sort = sort_mode if sort_mode is not None else existing.sort_mode

        if force or expected_version is None:
            self.db.execute(
                """
                UPDATE tasks_lists
                SET name = ?, sort_mode = ?, version = version + 1, updated_at = datetime('now')
                WHERE id = ?
                """,
                [new_name, new_sort, list_id],
            )
        else:
            cur = self.db.execute(
                """
                UPDATE tasks_lists
                SET name = ?, sort_mode = ?, version = version + 1, updated_at = datetime('now')
                WHERE id = ? AND version = ?
                """,
                [new_name, new_sort, list_id, expected_version],
            )
            if cur.rowcount == 0:
                latest = self.get_list(list_id)
                if latest is None:
                    raise TaskNotFoundError(f"Task list not found: {list_id}")
                raise VersionConflictError(
                    entity_type="task_list",
                    entity_id=list_id,
                    expected_version=expected_version,
                    current_version=latest.version,
                    current=latest,
                )

        self.db.commit()
        updated = self.get_list(list_id)
        assert updated is not None
        return updated

    def delete_list(
        self,
        list_id: str,
        *,
        expected_version: Optional[int] = None,
        force: bool = False,
    ) -> None:
        existing = self.get_list(list_id)
        if existing is None:
            raise TaskNotFoundError(f"Task list not found: {list_id}")

        if force or expected_version is None:
            self.db.execute("DELETE FROM tasks_lists WHERE id = ?", [list_id])
        else:
            cur = self.db.execute(
                "DELETE FROM tasks_lists WHERE id = ? AND version = ?",
                [list_id, expected_version],
            )
            if cur.rowcount == 0:
                latest = self.get_list(list_id)
                if latest is None:
                    raise TaskNotFoundError(f"Task list not found: {list_id}")
                raise VersionConflictError(
                    entity_type="task_list",
                    entity_id=list_id,
                    expected_version=expected_version,
                    current_version=latest.version,
                    current=latest,
                )
        self.db.commit()

    def bump_list_version(self, list_id: str):
        self.db.execute(
            "UPDATE tasks_lists SET version = version + 1, updated_at = datetime('now') WHERE id = ?",
            [list_id],
        )

    # ---- Tasks ----

    def get_task(self, task_id: str) -> Optional[TaskItem]:
        row = self.db.execute(
            """
            SELECT t.*, l.name AS list_name
            FROM tasks_items t
            JOIN tasks_lists l ON l.id = t.list_id
            WHERE t.id = ?
            """,
            [task_id],
        ).fetchone()
        return _row_to_task(row) if row is not None else None

    def get_tasks_for_list(
        self,
        list_id: str,
        *,
        completed: bool = False,
        sort_mode: str = "manual",
    ) -> list[TaskItem]:
        if completed:
            order_sql = "t.completed_at DESC, t.updated_at DESC"
        elif sort_mode == "due_date":
            order_sql = "CASE WHEN t.due_date IS NULL THEN 1 ELSE 0 END ASC, t.due_date ASC, t.position ASC, t.created_at ASC"
        elif sort_mode == "title":
            order_sql = "LOWER(t.title) ASC, t.position ASC, t.created_at ASC"
        else:
            order_sql = "t.position ASC, t.created_at ASC"

        rows = self.db.execute(
            f"""
            SELECT t.*, l.name AS list_name
            FROM tasks_items t
            JOIN tasks_lists l ON l.id = t.list_id
            WHERE t.list_id = ? AND t.completed = ?
            ORDER BY {order_sql}
            """,
            [list_id, 1 if completed else 0],
        ).fetchall()
        return [_row_to_task(r) for r in rows]

    def get_all_incomplete_tasks(self, sort_mode: str = "due_date") -> list[TaskItem]:
        if sort_mode == "title":
            order_sql = "LOWER(t.title) ASC, l.position ASC, t.position ASC"
        elif sort_mode == "list":
            order_sql = "l.position ASC, t.position ASC, t.created_at ASC"
        else:
            order_sql = "CASE WHEN t.due_date IS NULL THEN 1 ELSE 0 END ASC, t.due_date ASC, l.position ASC, t.position ASC"

        rows = self.db.execute(
            f"""
            SELECT t.*, l.name AS list_name
            FROM tasks_items t
            JOIN tasks_lists l ON l.id = t.list_id
            WHERE t.completed = 0
            ORDER BY {order_sql}
            """
        ).fetchall()
        return [_row_to_task(r) for r in rows]

    def create_task(
        self,
        *,
        list_id: str,
        title: str,
        notes: str = "",
        due_date: Optional[str] = None,
        recurrence_freq: Optional[str] = None,
        recurrence_interval: int = 1,
        position: Optional[int] = None,
    ) -> TaskItem:
        if position is None:
            # Place new tasks at the top of the list (min position - 1) like Google Tasks.
            min_pos = self.db.execute(
                "SELECT MIN(position) FROM tasks_items WHERE list_id = ? AND completed = 0",
                [list_id],
            ).fetchone()[0]
            position = 0 if min_pos is None else min_pos - 1

        task_id = generate_uid("task")
        self.db.execute(
            """
            INSERT INTO tasks_items (
                id, list_id, title, notes, due_date,
                recurrence_freq, recurrence_interval,
                completed, completed_at, position, version
            )
            VALUES (?, ?, ?, ?, ?, ?, ?, 0, NULL, ?, 1)
            """,
            [
                task_id,
                list_id,
                title,
                notes,
                due_date,
                recurrence_freq,
                recurrence_interval,
                position,
            ],
        )
        self.bump_list_version(list_id)
        self.db.commit()
        created = self.get_task(task_id)
        assert created is not None
        return created

    def update_task(
        self,
        task_id: str,
        *,
        list_id: str,
        title: str,
        notes: str,
        due_date: Optional[str],
        recurrence_freq: Optional[str],
        recurrence_interval: int,
        expected_version: Optional[int] = None,
        force: bool = False,
    ) -> TaskItem:
        existing = self.get_task(task_id)
        if existing is None:
            raise TaskNotFoundError(f"Task not found: {task_id}")

        old_list_id = existing.list_id
        new_position = existing.position
        if list_id != old_list_id:
            min_pos = self.db.execute(
                "SELECT MIN(position) FROM tasks_items WHERE list_id = ? AND completed = 0",
                [list_id],
            ).fetchone()[0]
            new_position = 0 if min_pos is None else min_pos - 1

        if force or expected_version is None:
            self.db.execute(
                """
                UPDATE tasks_items
                SET list_id = ?, title = ?, notes = ?, due_date = ?,
                    recurrence_freq = ?, recurrence_interval = ?,
                    position = ?, version = version + 1, updated_at = datetime('now')
                WHERE id = ?
                """,
                [
                    list_id,
                    title,
                    notes,
                    due_date,
                    recurrence_freq,
                    recurrence_interval,
                    new_position,
                    task_id,
                ],
            )
        else:
            cur = self.db.execute(
                """
                UPDATE tasks_items
                SET list_id = ?, title = ?, notes = ?, due_date = ?,
                    recurrence_freq = ?, recurrence_interval = ?,
                    position = ?, version = version + 1, updated_at = datetime('now')
                WHERE id = ? AND version = ?
                """,
                [
                    list_id,
                    title,
                    notes,
                    due_date,
                    recurrence_freq,
                    recurrence_interval,
                    new_position,
                    task_id,
                    expected_version,
                ],
            )
            if cur.rowcount == 0:
                latest = self.get_task(task_id)
                if latest is None:
                    raise TaskNotFoundError(f"Task not found: {task_id}")
                raise VersionConflictError(
                    entity_type="task",
                    entity_id=task_id,
                    expected_version=expected_version,
                    current_version=latest.version,
                    current=latest,
                )

        self.bump_list_version(old_list_id)
        if list_id != old_list_id:
            self.bump_list_version(list_id)
        self.db.commit()
        updated = self.get_task(task_id)
        assert updated is not None
        return updated

    def set_task_completed(
        self,
        task_id: str,
        *,
        completed: bool,
        expected_version: Optional[int] = None,
        force: bool = False,
    ) -> TaskItem:
        existing = self.get_task(task_id)
        if existing is None:
            raise TaskNotFoundError(f"Task not found: {task_id}")

        completed_int = 1 if completed else 0
        if force or expected_version is None:
            self.db.execute(
                """
                UPDATE tasks_items
                SET completed = ?,
                    completed_at = CASE WHEN ? = 1 THEN datetime('now') ELSE NULL END,
                    version = version + 1,
                    updated_at = datetime('now')
                WHERE id = ?
                """,
                [completed_int, completed_int, task_id],
            )
        else:
            cur = self.db.execute(
                """
                UPDATE tasks_items
                SET completed = ?,
                    completed_at = CASE WHEN ? = 1 THEN datetime('now') ELSE NULL END,
                    version = version + 1,
                    updated_at = datetime('now')
                WHERE id = ? AND version = ?
                """,
                [completed_int, completed_int, task_id, expected_version],
            )
            if cur.rowcount == 0:
                latest = self.get_task(task_id)
                if latest is None:
                    raise TaskNotFoundError(f"Task not found: {task_id}")
                raise VersionConflictError(
                    entity_type="task",
                    entity_id=task_id,
                    expected_version=expected_version,
                    current_version=latest.version,
                    current=latest,
                )

        self.bump_list_version(existing.list_id)
        self.db.commit()
        updated = self.get_task(task_id)
        assert updated is not None
        return updated

    def delete_task(
        self,
        task_id: str,
        *,
        expected_version: Optional[int] = None,
        force: bool = False,
    ) -> TaskItem:
        existing = self.get_task(task_id)
        if existing is None:
            raise TaskNotFoundError(f"Task not found: {task_id}")

        if force or expected_version is None:
            self.db.execute("DELETE FROM tasks_items WHERE id = ?", [task_id])
        else:
            cur = self.db.execute(
                "DELETE FROM tasks_items WHERE id = ? AND version = ?",
                [task_id, expected_version],
            )
            if cur.rowcount == 0:
                latest = self.get_task(task_id)
                if latest is None:
                    raise TaskNotFoundError(f"Task not found: {task_id}")
                raise VersionConflictError(
                    entity_type="task",
                    entity_id=task_id,
                    expected_version=expected_version,
                    current_version=latest.version,
                    current=latest,
                )
        self.bump_list_version(existing.list_id)
        self.db.commit()
        return existing

    def delete_completed_in_list(self, list_id: str) -> int:
        cur = self.db.execute(
            "DELETE FROM tasks_items WHERE list_id = ? AND completed = 1",
            [list_id],
        )
        if cur.rowcount > 0:
            self.bump_list_version(list_id)
        self.db.commit()
        return cur.rowcount

    def reorder_tasks(
        self,
        list_id: str,
        task_ids: list[str],
        *,
        expected_version: Optional[int] = None,
        force: bool = False,
    ) -> TaskList:
        existing = self.get_list(list_id)
        if existing is None:
            raise TaskNotFoundError(f"Task list not found: {list_id}")

        if not force and expected_version is not None:
            cur = self.db.execute(
                """
                UPDATE tasks_lists
                SET sort_mode = 'manual', version = version + 1, updated_at = datetime('now')
                WHERE id = ? AND version = ?
                """,
                [list_id, expected_version],
            )
            if cur.rowcount == 0:
                latest = self.get_list(list_id)
                if latest is None:
                    raise TaskNotFoundError(f"Task list not found: {list_id}")
                raise VersionConflictError(
                    entity_type="task_list",
                    entity_id=list_id,
                    expected_version=expected_version,
                    current_version=latest.version,
                    current=latest,
                )
        else:
            self.db.execute(
                """
                UPDATE tasks_lists
                SET sort_mode = 'manual', version = version + 1, updated_at = datetime('now')
                WHERE id = ?
                """,
                [list_id],
            )

        for idx, tid in enumerate(task_ids):
            self.db.execute(
                """
                UPDATE tasks_items
                SET position = ?, updated_at = datetime('now')
                WHERE id = ? AND list_id = ? AND completed = 0
                """,
                [idx, tid, list_id],
            )
        self.db.commit()
        updated = self.get_list(list_id)
        assert updated is not None
        return updated

    # ---- Sync State ----

    def get_sync_state(self) -> dict:
        sp = self.get_scratchpad()
        list_rows = self.db.execute(
            "SELECT id, version FROM tasks_lists ORDER BY position ASC, created_at ASC"
        ).fetchall()
        list_versions = {r["id"]: r["version"] for r in list_rows}
        task_agg = self.db.execute(
            "SELECT COUNT(1) AS cnt, COALESCE(SUM(version), 0) AS ver_sum FROM tasks_items"
        ).fetchone()
        fingerprint = "|".join(
            [
                f"lists:{','.join(f'{k}:{v}' for k, v in list_versions.items())}",
                f"tasks:{task_agg['cnt']}:{task_agg['ver_sum']}",
            ]
        )
        return {
            "scratchpad_version": sp.version,
            "list_versions": list_versions,
            "tasks_fingerprint": fingerprint,
        }
