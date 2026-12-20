from __future__ import annotations

import calendar
from datetime import date, timedelta
from typing import Optional

from src.modules.tasks.models import VALID_RECURRENCE_FREQS, TaskValidationError


def _add_months(anchor: date, months: int) -> date:
    total_months = (anchor.year * 12 + (anchor.month - 1)) + months
    year = total_months // 12
    month = (total_months % 12) + 1
    last_day = calendar.monthrange(year, month)[1]
    return date(year, month, min(anchor.day, last_day))


def _add_years(anchor: date, years: int) -> date:
    year = anchor.year + years
    last_day = calendar.monthrange(year, anchor.month)[1]
    return date(year, anchor.month, min(anchor.day, last_day))


def _step_from_anchor(anchor: date, freq: str, interval: int, steps: int) -> date:
    total = interval * steps
    if freq == "daily":
        return anchor + timedelta(days=total)
    if freq == "weekly":
        return anchor + timedelta(weeks=total)
    if freq == "monthly":
        return _add_months(anchor, total)
    if freq == "yearly":
        return _add_years(anchor, total)
    raise TaskValidationError(f"Unsupported recurrence frequency: {freq!r}")


def next_occurrence_date(
    due_date_str: Optional[str],
    freq: str,
    interval: int,
    today: date,
) -> str:
    """Compute the next due date (YYYY-MM-DD) for a recurring task.

    Advances from the scheduled due date (or today if unset) along the original
    cadence until the resulting date is strictly after ``today``.
    """
    if freq not in VALID_RECURRENCE_FREQS:
        raise TaskValidationError(f"Unsupported recurrence frequency: {freq!r}")
    if interval < 1:
        raise TaskValidationError("Recurrence interval must be at least 1")

    if due_date_str:
        anchor = date.fromisoformat(due_date_str[:10])
    else:
        anchor = today

    steps = 1
    candidate = _step_from_anchor(anchor, freq, interval, steps)
    while candidate <= today:
        steps += 1
        candidate = _step_from_anchor(anchor, freq, interval, steps)

    return candidate.isoformat()


def format_recurrence(freq: Optional[str], interval: int = 1) -> str:
    if not freq:
        return ""
    interval = max(1, int(interval or 1))
    if interval == 1:
        return {
            "daily": "Daily",
            "weekly": "Weekly",
            "monthly": "Monthly",
            "yearly": "Yearly",
        }.get(freq, "")
    unit = {
        "daily": "days",
        "weekly": "weeks",
        "monthly": "months",
        "yearly": "years",
    }.get(freq, "")
    return f"Every {interval} {unit}" if unit else ""
