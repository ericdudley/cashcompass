from __future__ import annotations

from datetime import date, datetime
from typing import Callable, Optional

from src.modules.tasks.models import (
    VALID_ALL_SORT_MODES,
    VALID_RECURRENCE_FREQS,
    VALID_SORT_MODES,
    ScratchpadNote,
    TaskItem,
    TaskList,
    TaskNotFoundError,
    TaskValidationError,
)
from src.modules.tasks.recurrence import next_occurrence_date
from src.modules.tasks.repository import TasksRepository
from src.platform.dates import local_today


def _normalize_due_date(raw: Optional[str]) -> Optional[str]:
    if raw is None:
        return None
    val = raw.strip()
    if not val:
        return None
    try:
        parsed = datetime.strptime(val[:10], "%Y-%m-%d").date()
        return parsed.isoformat()
    except ValueError as exc:
        raise TaskValidationError(f"Invalid due date: {raw!r}") from exc


def _normalize_recurrence(
    freq: Optional[str],
    interval_raw: Optional[int | str],
) -> tuple[Optional[str], int]:
    if freq is None:
        return None, 1
    clean_freq = freq.strip().lower()
    if not clean_freq or clean_freq == "none":
        return None, 1
    if clean_freq not in VALID_RECURRENCE_FREQS:
        raise TaskValidationError(f"Invalid recurrence frequency: {freq!r}")

    if interval_raw is None or interval_raw == "":
        interval = 1
    else:
        try:
            interval = int(interval_raw)
        except (TypeError, ValueError) as exc:
            raise TaskValidationError("Recurrence interval must be a positive integer") from exc
    if interval < 1 or interval > 365:
        raise TaskValidationError("Recurrence interval must be between 1 and 365")
    return clean_freq, interval


class TasksService:
    def __init__(self, repo: TasksRepository, today_fn: Callable[[], date] = local_today):
        self.repo = repo
        self.today_fn = today_fn

    # ---- Scratchpad ----

    def get_scratchpad(self) -> ScratchpadNote:
        return self.repo.get_scratchpad()

    def save_scratchpad(
        self,
        content: str,
        *,
        expected_version: Optional[int] = None,
        force: bool = False,
    ) -> ScratchpadNote:
        return self.repo.save_scratchpad(
            content,
            expected_version=expected_version,
            force=force,
        )

    # ---- Lists ----

    def get_lists(self) -> list[TaskList]:
        lists = self.repo.get_lists()
        if not lists:
            self.repo.ensure_defaults()
            lists = self.repo.get_lists()
        return lists

    def get_list(self, list_id: str) -> Optional[TaskList]:
        return self.repo.get_list(list_id)

    def create_list(self, name: str) -> TaskList:
        clean = name.strip()
        if not clean:
            raise TaskValidationError("List name is required")
        if len(clean) > 100:
            raise TaskValidationError("List name must be 100 characters or fewer")
        return self.repo.create_list(clean)

    def update_list(
        self,
        list_id: str,
        *,
        name: Optional[str] = None,
        sort_mode: Optional[str] = None,
        expected_version: Optional[int] = None,
        force: bool = False,
    ) -> TaskList:
        clean_name = None
        if name is not None:
            clean_name = name.strip()
            if not clean_name:
                raise TaskValidationError("List name is required")
            if len(clean_name) > 100:
                raise TaskValidationError("List name must be 100 characters or fewer")

        clean_sort = None
        if sort_mode is not None:
            clean_sort = sort_mode.strip().lower()
            if clean_sort not in VALID_SORT_MODES:
                raise TaskValidationError(f"Invalid sort mode: {sort_mode!r}")

        return self.repo.update_list(
            list_id,
            name=clean_name,
            sort_mode=clean_sort,
            expected_version=expected_version,
            force=force,
        )

    def delete_list(
        self,
        list_id: str,
        *,
        expected_version: Optional[int] = None,
        force: bool = False,
    ) -> None:
        lists = self.get_lists()
        if len(lists) <= 1:
            raise TaskValidationError("You must keep at least one task list")
        self.repo.delete_list(list_id, expected_version=expected_version, force=force)

    def reorder_tasks(
        self,
        list_id: str,
        task_ids: list[str],
        *,
        expected_version: Optional[int] = None,
        force: bool = False,
    ) -> TaskList:
        cleaned = [tid.strip() for tid in task_ids if tid and tid.strip()]
        return self.repo.reorder_tasks(
            list_id,
            cleaned,
            expected_version=expected_version,
            force=force,
        )

    def delete_completed_in_list(self, list_id: str) -> int:
        if self.repo.get_list(list_id) is None:
            raise TaskNotFoundError(f"Task list not found: {list_id}")
        return self.repo.delete_completed_in_list(list_id)

    # ---- Tasks ----

    def get_task(self, task_id: str) -> Optional[TaskItem]:
        return self.repo.get_task(task_id)

    def get_tasks_for_list(
        self,
        list_id: str,
        *,
        completed: bool = False,
        sort_mode: Optional[str] = None,
    ) -> list[TaskItem]:
        task_list = self.repo.get_list(list_id)
        if task_list is None:
            raise TaskNotFoundError(f"Task list not found: {list_id}")
        effective_sort = sort_mode if sort_mode in VALID_SORT_MODES else task_list.sort_mode
        return self.repo.get_tasks_for_list(
            list_id,
            completed=completed,
            sort_mode=effective_sort,
        )

    def get_all_incomplete_tasks(self, sort_mode: str = "due_date") -> list[TaskItem]:
        effective_sort = sort_mode if sort_mode in VALID_ALL_SORT_MODES else "due_date"
        return self.repo.get_all_incomplete_tasks(sort_mode=effective_sort)

    def create_task(
        self,
        *,
        list_id: str,
        title: str,
        notes: str = "",
        due_date: Optional[str] = None,
        recurrence_freq: Optional[str] = None,
        recurrence_interval: Optional[int | str] = 1,
    ) -> TaskItem:
        if self.repo.get_list(list_id) is None:
            raise TaskNotFoundError(f"Task list not found: {list_id}")
        clean_title = title.strip()
        if not clean_title:
            raise TaskValidationError("Task title is required")
        if len(clean_title) > 300:
            raise TaskValidationError("Task title must be 300 characters or fewer")
        clean_notes = notes.strip() if notes else ""
        clean_due = _normalize_due_date(due_date)
        clean_freq, clean_interval = _normalize_recurrence(recurrence_freq, recurrence_interval)
        if clean_freq and not clean_due:
            # Recurring tasks anchor to today if no due date was explicitly chosen.
            clean_due = self.today_fn().isoformat()

        return self.repo.create_task(
            list_id=list_id,
            title=clean_title,
            notes=clean_notes,
            due_date=clean_due,
            recurrence_freq=clean_freq,
            recurrence_interval=clean_interval,
        )

    def update_task(
        self,
        task_id: str,
        *,
        list_id: Optional[str] = None,
        title: str,
        notes: str = "",
        due_date: Optional[str] = None,
        recurrence_freq: Optional[str] = None,
        recurrence_interval: Optional[int | str] = 1,
        expected_version: Optional[int] = None,
        force: bool = False,
    ) -> TaskItem:
        existing = self.repo.get_task(task_id)
        if existing is None:
            raise TaskNotFoundError(f"Task not found: {task_id}")

        target_list_id = list_id or existing.list_id
        if self.repo.get_list(target_list_id) is None:
            raise TaskNotFoundError(f"Task list not found: {target_list_id}")

        clean_title = title.strip()
        if not clean_title:
            raise TaskValidationError("Task title is required")
        if len(clean_title) > 300:
            raise TaskValidationError("Task title must be 300 characters or fewer")
        clean_notes = notes.strip() if notes else ""
        clean_due = _normalize_due_date(due_date)
        clean_freq, clean_interval = _normalize_recurrence(recurrence_freq, recurrence_interval)
        if clean_freq and not clean_due:
            clean_due = self.today_fn().isoformat()

        return self.repo.update_task(
            task_id,
            list_id=target_list_id,
            title=clean_title,
            notes=clean_notes,
            due_date=clean_due,
            recurrence_freq=clean_freq,
            recurrence_interval=clean_interval,
            expected_version=expected_version,
            force=force,
        )

    def toggle_task(
        self,
        task_id: str,
        *,
        expected_version: Optional[int] = None,
        force: bool = False,
    ) -> tuple[TaskItem, Optional[TaskItem]]:
        """Toggle a task's completion status.

        When completing a recurring task, marks the current instance completed
        and spawns the next occurrence, returning ``(updated_task, spawned_task)``.
        """
        existing = self.repo.get_task(task_id)
        if existing is None:
            raise TaskNotFoundError(f"Task not found: {task_id}")

        target_completed = not existing.completed
        updated = self.repo.set_task_completed(
            task_id,
            completed=target_completed,
            expected_version=expected_version,
            force=force,
        )

        spawned: Optional[TaskItem] = None
        if target_completed and existing.recurrence_freq:
            next_due = next_occurrence_date(
                existing.due_date,
                existing.recurrence_freq,
                existing.recurrence_interval,
                today=self.today_fn(),
            )
            spawned = self.repo.create_task(
                list_id=existing.list_id,
                title=existing.title,
                notes=existing.notes,
                due_date=next_due,
                recurrence_freq=existing.recurrence_freq,
                recurrence_interval=existing.recurrence_interval,
                position=existing.position,
            )

        return updated, spawned

    def delete_task(
        self,
        task_id: str,
        *,
        expected_version: Optional[int] = None,
        force: bool = False,
    ) -> TaskItem:
        return self.repo.delete_task(
            task_id,
            expected_version=expected_version,
            force=force,
        )

    def get_sync_state(self) -> dict:
        return self.repo.get_sync_state()
