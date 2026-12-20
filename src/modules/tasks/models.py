from __future__ import annotations

from dataclasses import dataclass
from typing import Any, Optional

VALID_SORT_MODES = ("manual", "due_date", "title")
VALID_ALL_SORT_MODES = ("due_date", "title", "list")
VALID_RECURRENCE_FREQS = ("daily", "weekly", "monthly", "yearly")
DEFAULT_LIST_NAME = "My Tasks"


@dataclass
class TaskList:
    id: str
    name: str
    position: int = 0
    sort_mode: str = "manual"
    version: int = 1
    created_at: str = ""
    updated_at: str = ""
    incomplete_count: int = 0


@dataclass
class TaskItem:
    id: str
    list_id: str
    title: str
    notes: str = ""
    due_date: Optional[str] = None
    recurrence_freq: Optional[str] = None
    recurrence_interval: int = 1
    completed: bool = False
    completed_at: Optional[str] = None
    position: int = 0
    version: int = 1
    created_at: str = ""
    updated_at: str = ""
    list_name: str = ""


@dataclass
class ScratchpadNote:
    content: str = ""
    version: int = 1
    updated_at: str = ""


class TaskValidationError(ValueError):
    pass


class TaskNotFoundError(LookupError):
    pass


class VersionConflictError(Exception):
    def __init__(
        self,
        entity_type: str,
        entity_id: str,
        expected_version: int,
        current_version: int,
        current: Any = None,
    ):
        self.entity_type = entity_type
        self.entity_id = entity_id
        self.expected_version = expected_version
        self.current_version = current_version
        self.current = current
        super().__init__(
            f"Version conflict on {entity_type} {entity_id}: "
            f"expected v{expected_version}, current v{current_version}"
        )
