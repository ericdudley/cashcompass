from __future__ import annotations

from datetime import date
from typing import Optional
from urllib.parse import urlencode

from fasthtml.common import *

from src.modules.tasks.models import ScratchpadNote, TaskItem, TaskList
from src.modules.tasks.recurrence import format_recurrence
from src.platform.dates import fmt_date_with_context, local_today


def _workspace_url(view: str, list_id: Optional[str], sort: Optional[str] = None) -> str:
    params: dict[str, str] = {}
    if view == "all":
        params["view"] = "all"
    elif list_id:
        params["list"] = list_id
    if sort:
        params["sort"] = sort
    qs = urlencode(params)
    return f"/tasks/workspace?{qs}" if qs else "/tasks/workspace"


def _page_url(view: str, list_id: Optional[str], sort: Optional[str] = None) -> str:
    params: dict[str, str] = {}
    if view == "all":
        params["view"] = "all"
    elif list_id:
        params["list"] = list_id
    if sort:
        params["sort"] = sort
    qs = urlencode(params)
    return f"/tasks?{qs}" if qs else "/tasks"


def _due_badge(due_date: Optional[str], today: date, completed: bool = False):
    if not due_date:
        return None
    label = fmt_date_with_context(due_date, today=today)
    if completed:
        cls = "badge badge-ghost badge-xs text-[11px] cc-muted"
    else:
        try:
            parsed = date.fromisoformat(due_date[:10])
        except ValueError:
            parsed = today
        if parsed < today:
            cls = "badge badge-error badge-outline badge-xs text-[11px]"
        elif parsed == today:
            cls = "badge badge-primary badge-outline badge-xs text-[11px]"
        else:
            cls = "badge badge-ghost badge-xs text-[11px] cc-muted"
    return Span(label, cls=cls, data_testid="task-due-badge")


def _recurrence_badge(freq: Optional[str], interval: int = 1):
    label = format_recurrence(freq, interval)
    if not label:
        return None
    return Span(
        f"↻ {label}",
        cls="badge badge-ghost badge-xs text-[11px] cc-muted",
        data_testid="task-recurrence-badge",
    )


def _conflict_banner(message: str, reload_url: str):
    return Div(
        Div(
            Span(message, cls="text-sm font-medium"),
            Button(
                "Reload latest",
                type="button",
                hx_get=reload_url,
                hx_target="#tasks-workspace",
                hx_swap="outerHTML",
                data_testid="tasks-conflict-reload",
                cls="btn btn-xs btn-warning",
            ),
            cls="flex flex-wrap items-center justify-between gap-2 w-full",
        ),
        role="alert",
        data_testid="tasks-conflict-banner",
        cls="alert alert-warning alert-soft text-sm py-2.5 px-3.5 rounded-xl",
    )


def _error_banner(message: str):
    return Div(
        Span(message, cls="text-sm"),
        role="alert",
        data_testid="tasks-error-banner",
        cls="alert alert-error alert-soft text-sm py-2.5 px-3.5 rounded-xl",
    )


def task_row(
    task: TaskItem,
    *,
    view: str,
    active_list_id: Optional[str],
    sort: str,
    today: Optional[date] = None,
    draggable: bool = False,
):
    ref_today = today if today is not None else local_today()
    show_list_badge = view == "all"

    meta_items = []
    due_el = _due_badge(task.due_date, ref_today, completed=task.completed)
    if due_el is not None:
        meta_items.append(due_el)
    rec_el = _recurrence_badge(task.recurrence_freq, task.recurrence_interval)
    if rec_el is not None:
        meta_items.append(rec_el)
    if show_list_badge and task.list_name:
        meta_items.append(
            Span(
                task.list_name,
                cls="badge badge-neutral badge-xs text-[11px]",
                data_testid="task-list-badge",
            )
        )

    toggle_vals = {
        "expected_version": str(task.version),
        "view": view,
        "list_id": active_list_id or "",
        "sort": sort,
    }
    delete_vals = dict(toggle_vals)

    edit_qs = urlencode(
        {
            "view": view,
            "list_id": active_list_id or "",
            "sort": sort,
        }
    )

    handle = (
        Span(
            "⋮⋮",
            title="Drag to reorder",
            aria_label="Drag to reorder",
            data_testid="task-drag-handle",
            cls="tasks-drag-handle cursor-grab text-xs cc-subtle select-none px-1 py-1 rounded hover:text-base-content",
        )
        if draggable and not task.completed
        else None
    )

    check_cls = (
        "tasks-check-btn tasks-check-done"
        if task.completed
        else "tasks-check-btn"
    )
    check_icon = "✓" if task.completed else ""

    title_cls = (
        "text-sm font-medium line-through cc-muted break-words"
        if task.completed
        else "text-sm font-medium text-base-content break-words"
    )

    body_children = [Div(task.title, cls=title_cls, data_testid="task-title")]
    if task.notes:
        body_children.append(
            P(
                task.notes,
                cls="text-xs cc-muted whitespace-pre-line line-clamp-2 mt-0.5",
                data_testid="task-notes-preview",
            )
        )
    if meta_items:
        body_children.append(
            Div(*meta_items, cls="flex flex-wrap items-center gap-1.5 mt-1.5")
        )

    row_attrs: dict = {
        "id": f"task-row-{task.id}",
        "data_testid": "task-row",
        "data_task_id": task.id,
        "data_task_version": str(task.version),
        "data_completed": "true" if task.completed else "false",
        "cls": "tasks-item-row group flex items-start gap-2.5 rounded-xl px-3 py-2.5 transition-colors hover:bg-base-200/50",
    }
    if draggable and not task.completed:
        row_attrs["draggable"] = "true"
        row_attrs["data_draggable_task"] = "true"

    return Li(
        handle,
        Button(
            check_icon,
            type="button",
            aria_label="Mark incomplete" if task.completed else "Mark complete",
            title="Mark incomplete" if task.completed else "Mark complete",
            hx_post=f"/tasks/items/{task.id}/toggle",
            hx_vals=toggle_vals,
            hx_target="#tasks-workspace",
            hx_swap="outerHTML",
            data_testid="task-toggle",
            cls=check_cls,
        ),
        Div(
            *body_children,
            hx_get=f"/tasks/items/{task.id}/edit?{edit_qs}",
            hx_target=f"#task-row-{task.id}",
            hx_swap="outerHTML",
            role="button",
            tabindex="0",
            data_testid="task-body",
            cls="flex-1 min-w-0 cursor-pointer",
        ),
        Button(
            "✕",
            type="button",
            aria_label="Delete task",
            title="Delete task",
            hx_delete=f"/tasks/items/{task.id}",
            hx_vals=delete_vals,
            hx_target="#tasks-workspace",
            hx_swap="outerHTML",
            data_testid="task-delete",
            cls="btn btn-ghost btn-xs opacity-60 sm:opacity-0 sm:group-hover:opacity-100 focus:opacity-100 text-base-content/60 hover:text-error shrink-0",
        ),
        **row_attrs,
    )


def task_row_edit(
    task: TaskItem,
    lists: list[TaskList],
    *,
    view: str,
    active_list_id: Optional[str],
    sort: str,
    error_message: str = "",
    conflict_server_task: Optional[TaskItem] = None,
    draft_title: Optional[str] = None,
    draft_notes: Optional[str] = None,
    draft_due_date: Optional[str] = None,
    draft_recurrence_freq: Optional[str] = None,
    draft_recurrence_interval: Optional[int] = None,
    draft_list_id: Optional[str] = None,
):
    cur_title = draft_title if draft_title is not None else task.title
    cur_notes = draft_notes if draft_notes is not None else task.notes
    cur_due = draft_due_date if draft_due_date is not None else (task.due_date or "")
    cur_freq = draft_recurrence_freq if draft_recurrence_freq is not None else (task.recurrence_freq or "")
    cur_interval = (
        draft_recurrence_interval
        if draft_recurrence_interval is not None
        else (task.recurrence_interval or 1)
    )
    cur_list_id = draft_list_id if draft_list_id is not None else task.list_id

    cancel_qs = urlencode({"view": view, "list_id": active_list_id or "", "sort": sort})

    conflict_box = None
    if conflict_server_task is not None:
        server_meta = []
        if conflict_server_task.due_date:
            server_meta.append(f"Due: {conflict_server_task.due_date}")
        rec_lbl = format_recurrence(
            conflict_server_task.recurrence_freq,
            conflict_server_task.recurrence_interval,
        )
        if rec_lbl:
            server_meta.append(f"Repeat: {rec_lbl}")
        server_summary = f"Latest version (v{conflict_server_task.version}): \"{conflict_server_task.title}\""
        if server_meta:
            server_summary += f" ({', '.join(server_meta)})"

        conflict_box = Div(
            Div(
                P(
                    "This task was updated in another tab.",
                    cls="text-xs font-semibold text-warning",
                ),
                P(server_summary, cls="text-xs cc-muted mt-0.5"),
                (
                    P(
                        f"Notes: {conflict_server_task.notes}",
                        cls="text-xs cc-muted mt-0.5 whitespace-pre-line",
                    )
                    if conflict_server_task.notes
                    else None
                ),
                cls="flex-1 min-w-0",
            ),
            Div(
                Button(
                    "Reload latest",
                    type="button",
                    hx_get=f"/tasks/items/{task.id}/edit?{cancel_qs}",
                    hx_target=f"#task-row-{task.id}",
                    hx_swap="outerHTML",
                    data_testid="task-conflict-reload",
                    cls="btn btn-xs btn-warning",
                ),
                Button(
                    "Force save",
                    type="submit",
                    name="force",
                    value="true",
                    data_testid="task-conflict-force",
                    cls="btn btn-xs btn-outline btn-warning",
                ),
                cls="flex items-center gap-2 shrink-0",
            ),
            role="alert",
            data_testid="task-edit-conflict",
            cls="flex flex-col sm:flex-row sm:items-center justify-between gap-2 rounded-lg border border-warning/40 bg-warning/10 p-2.5",
        )

    freq_options = [
        ("", "Does not repeat"),
        ("daily", "Daily"),
        ("weekly", "Weekly"),
        ("monthly", "Monthly"),
        ("yearly", "Yearly"),
    ]

    return Li(
        Form(
            conflict_box,
            _error_banner(error_message) if error_message else None,
            Input(type="hidden", name="expected_version", value=str(task.version)),
            Input(type="hidden", name="view", value=view),
            Input(type="hidden", name="active_list_id", value=active_list_id or ""),
            Input(type="hidden", name="sort", value=sort),
            Div(
                Input(
                    type="text",
                    name="title",
                    value=cur_title,
                    placeholder="Task title",
                    required=True,
                    autofocus=True,
                    data_testid="task-edit-title",
                    cls="input input-sm input-bordered w-full font-medium",
                ),
                Textarea(
                    cur_notes,
                    name="notes",
                    placeholder="Add details or notes…",
                    rows="2",
                    data_testid="task-edit-notes",
                    cls="textarea textarea-sm textarea-bordered w-full text-sm leading-relaxed",
                ),
                cls="flex flex-col gap-2",
            ),
            Div(
                Div(
                    Label("Due date", cls="text-[11px] cc-muted"),
                    Input(
                        type="date",
                        name="due_date",
                        value=cur_due,
                        data_testid="task-edit-due-date",
                        cls="input input-xs input-bordered w-full",
                    ),
                    cls="flex flex-col gap-1",
                ),
                Div(
                    Label("Repeat", cls="text-[11px] cc-muted"),
                    Select(
                        *[
                            Option(lbl, value=val, selected=(val == cur_freq))
                            for val, lbl in freq_options
                        ],
                        name="recurrence_freq",
                        data_testid="task-edit-recurrence-freq",
                        cls="select select-xs select-bordered w-full",
                    ),
                    cls="flex flex-col gap-1",
                ),
                Div(
                    Label("Every", cls="text-[11px] cc-muted"),
                    Input(
                        type="number",
                        name="recurrence_interval",
                        value=str(cur_interval),
                        min="1",
                        max="365",
                        data_testid="task-edit-recurrence-interval",
                        cls="input input-xs input-bordered w-full",
                    ),
                    cls="flex flex-col gap-1",
                ),
                Div(
                    Label("List", cls="text-[11px] cc-muted"),
                    Select(
                        *[
                            Option(lst.name, value=lst.id, selected=(lst.id == cur_list_id))
                            for lst in lists
                        ],
                        name="list_id",
                        data_testid="task-edit-list",
                        cls="select select-xs select-bordered w-full",
                    ),
                    cls="flex flex-col gap-1",
                ),
                cls="grid grid-cols-2 sm:grid-cols-4 gap-2",
            ),
            Div(
                Div(
                    Button(
                        "Save",
                        type="submit",
                        data_testid="task-edit-save",
                        cls="btn btn-primary btn-xs",
                    ),
                    Button(
                        "Cancel",
                        type="button",
                        hx_get=f"/tasks/items/{task.id}?{cancel_qs}",
                        hx_target=f"#task-row-{task.id}",
                        hx_swap="outerHTML",
                        data_testid="task-edit-cancel",
                        cls="btn btn-ghost btn-xs",
                    ),
                    cls="flex items-center gap-2",
                ),
                Button(
                    "Delete",
                    type="button",
                    hx_delete=f"/tasks/items/{task.id}",
                    hx_vals={
                        "expected_version": str(task.version),
                        "view": view,
                        "list_id": active_list_id or "",
                        "sort": sort,
                    },
                    hx_target="#tasks-workspace",
                    hx_swap="outerHTML",
                    data_testid="task-edit-delete",
                    cls="btn btn-ghost btn-xs text-error",
                ),
                cls="flex items-center justify-between pt-1",
            ),
            hx_put=f"/tasks/items/{task.id}",
            hx_target="#tasks-workspace",
            hx_swap="outerHTML",
            data_testid="task-edit-form",
            data_inline_task_editor="true",
            cls="flex flex-col gap-2.5 w-full",
        ),
        id=f"task-row-{task.id}",
        data_testid="task-row-editing",
        data_task_id=task.id,
        data_task_version=str(task.version),
        cls="rounded-xl border border-primary/40 bg-base-200/40 p-3.5",
    )


def tasks_sidebar(
    lists: list[TaskList],
    *,
    view: str,
    active_list_id: Optional[str],
):
    total_incomplete = sum(lst.incomplete_count for lst in lists)

    all_active = view == "all"
    all_cls = (
        "flex items-center justify-between gap-2 w-full rounded-xl px-3 py-2 text-sm font-semibold bg-primary/15 text-primary"
        if all_active
        else "flex items-center justify-between gap-2 w-full rounded-xl px-3 py-2 text-sm text-base-content/80 hover:bg-base-200/70"
    )

    list_buttons = []
    for lst in lists:
        is_active = view != "all" and active_list_id == lst.id
        cls = (
            "flex items-center justify-between gap-2 w-full rounded-xl px-3 py-2 text-sm font-semibold bg-primary/15 text-primary"
            if is_active
            else "flex items-center justify-between gap-2 w-full rounded-xl px-3 py-2 text-sm text-base-content/80 hover:bg-base-200/70"
        )
        list_buttons.append(
            Li(
                A(
                    Span(lst.name, cls="truncate"),
                    Span(
                        str(lst.incomplete_count),
                        cls="badge badge-xs badge-ghost cc-muted",
                        data_testid=f"list-count-{lst.id}",
                    ),
                    href=_page_url("list", lst.id),
                    hx_get=_workspace_url("list", lst.id),
                    hx_target="#tasks-workspace",
                    hx_swap="outerHTML",
                    hx_push_url=_page_url("list", lst.id),
                    data_testid=f"list-nav-{lst.id}",
                    data_list_id=lst.id,
                    data_list_name=lst.name,
                    cls=cls,
                )
            )
        )

    return Aside(
        Div(
            Div(
                Span("Views", cls="text-[11px] font-semibold uppercase tracking-wider cc-subtle px-2"),
                Ul(
                    Li(
                        A(
                            Span("All Tasks", cls="truncate"),
                            Span(
                                str(total_incomplete),
                                cls="badge badge-xs badge-ghost cc-muted",
                                data_testid="all-tasks-count",
                            ),
                            href=_page_url("all", None),
                            hx_get=_workspace_url("all", None),
                            hx_target="#tasks-workspace",
                            hx_swap="outerHTML",
                            hx_push_url=_page_url("all", None),
                            data_testid="nav-view-all",
                            cls=all_cls,
                        )
                    ),
                    cls="flex flex-col gap-1 mt-1",
                ),
                cls="flex flex-col",
            ),
            Div(cls="border-t border-base-300/60 my-3"),
            Div(
                Span("Lists", cls="text-[11px] font-semibold uppercase tracking-wider cc-subtle px-2"),
                Ul(*list_buttons, cls="flex flex-col gap-1 mt-1", data_testid="lists-nav"),
                cls="flex flex-col",
            ),
            Form(
                Input(
                    type="text",
                    name="name",
                    placeholder="New list…",
                    required=True,
                    maxlength="100",
                    data_testid="new-list-name",
                    cls="input input-xs input-bordered flex-1 min-w-0",
                ),
                Button(
                    "+",
                    type="submit",
                    aria_label="Create list",
                    title="Create list",
                    data_testid="create-list-submit",
                    cls="btn btn-xs btn-primary shrink-0",
                ),
                hx_post="/tasks/lists",
                hx_target="#tasks-workspace",
                hx_swap="outerHTML",
                data_testid="create-list-form",
                cls="flex items-center gap-1.5 mt-3 pt-3 border-t border-base-300/60",
            ),
            cls="cc-glass rounded-2xl p-3.5 flex flex-col",
        ),
        id="tasks-sidebar",
        data_testid="tasks-sidebar",
        cls="tasks-sidebar",
    )


def tasks_workspace(
    lists: list[TaskList],
    *,
    view: str,
    active_list: Optional[TaskList],
    incomplete_tasks: list[TaskItem],
    completed_tasks: list[TaskItem],
    sort: str,
    sync_fingerprint: str = "",
    alert_message: str = "",
    alert_kind: str = "",
    today: Optional[date] = None,
):
    ref_today = today if today is not None else local_today()
    active_list_id = active_list.id if active_list is not None else (lists[0].id if lists else "")
    is_all = view == "all"
    can_drag = (not is_all) and sort == "manual" and active_list is not None

    # Alert banner (conflict or validation error)
    alert_el = None
    if alert_message:
        if alert_kind == "conflict":
            alert_el = _conflict_banner(
                alert_message,
                _workspace_url(view, active_list_id if not is_all else None, sort),
            )
        else:
            alert_el = _error_banner(alert_message)

    # Header controls for active list or All Tasks
    if is_all:
        sort_options = [
            ("due_date", "Sort: Date"),
            ("title", "Sort: Title"),
            ("list", "Sort: List"),
        ]
        header_section = Div(
            Div(
                H2("All Tasks", cls="text-xl font-semibold text-base-content", data_testid="active-list-title"),
                Span(
                    f"{len(incomplete_tasks)} remaining",
                    cls="text-xs cc-muted",
                ),
                cls="flex items-baseline gap-2.5",
            ),
            Select(
                *[
                    Option(lbl, value=val, selected=(val == sort))
                    for val, lbl in sort_options
                ],
                name="sort",
                hx_get="/tasks/workspace?view=all",
                hx_target="#tasks-workspace",
                hx_swap="outerHTML",
                hx_include="this",
                data_testid="all-sort-select",
                cls="select select-xs select-bordered w-36",
            ),
            cls="flex flex-wrap items-center justify-between gap-3",
        )
    else:
        assert active_list is not None
        sort_options = [
            ("manual", "Sort: My order"),
            ("due_date", "Sort: Date"),
            ("title", "Sort: Title"),
        ]
        can_delete_list = len(lists) > 1
        header_section = Div(
            Div(
                Div(
                    H2(
                        active_list.name,
                        cls="text-xl font-semibold text-base-content truncate",
                        data_testid="active-list-title",
                    ),
                    Span(
                        f"{len(incomplete_tasks)} remaining",
                        cls="text-xs cc-muted shrink-0",
                    ),
                    cls="flex items-baseline gap-2.5 min-w-0",
                ),
                Details(
                    Summary(
                        "Rename",
                        data_testid="rename-list-toggle",
                        cls="btn btn-ghost btn-xs list-none",
                    ),
                    Form(
                        Input(type="hidden", name="expected_version", value=str(active_list.version)),
                        Input(
                            type="text",
                            name="name",
                            value=active_list.name,
                            required=True,
                            maxlength="100",
                            data_testid="rename-list-input",
                            cls="input input-xs input-bordered w-44",
                        ),
                        Button(
                            "Save",
                            type="submit",
                            data_testid="rename-list-submit",
                            cls="btn btn-xs btn-primary",
                        ),
                        hx_put=f"/tasks/lists/{active_list.id}",
                        hx_target="#tasks-workspace",
                        hx_swap="outerHTML",
                        data_testid="rename-list-form",
                        cls="dropdown-content menu bg-base-100 border border-base-300/80 rounded-xl z-30 mt-1 p-2 shadow-xl flex flex-row items-center gap-1.5",
                    ),
                    cls="dropdown",
                ),
                cls="flex flex-wrap items-center gap-2 min-w-0",
            ),
            Div(
                Select(
                    *[
                        Option(lbl, value=val, selected=(val == sort))
                        for val, lbl in sort_options
                    ],
                    name="sort_mode",
                    hx_put=f"/tasks/lists/{active_list.id}",
                    hx_vals={"expected_version": str(active_list.version)},
                    hx_target="#tasks-workspace",
                    hx_swap="outerHTML",
                    data_testid="list-sort-select",
                    cls="select select-xs select-bordered w-36",
                ),
                (
                    Button(
                        "Delete list",
                        type="button",
                        hx_delete=f"/tasks/lists/{active_list.id}",
                        hx_vals={"expected_version": str(active_list.version)},
                        hx_confirm=f'Delete list "{active_list.name}" and all its tasks?',
                        hx_target="#tasks-workspace",
                        hx_swap="outerHTML",
                        data_testid="delete-list-btn",
                        cls="btn btn-ghost btn-xs text-error",
                    )
                    if can_delete_list
                    else None
                ),
                cls="flex items-center gap-2 shrink-0",
            ),
            cls="flex flex-wrap items-center justify-between gap-3",
        )

    # Quick-add form
    default_target_list_id = active_list.id if active_list is not None else (lists[0].id if lists else "")
    quick_add_freq_options = [
        ("", "No repeat"),
        ("daily", "Daily"),
        ("weekly", "Weekly"),
        ("monthly", "Monthly"),
        ("yearly", "Yearly"),
    ]
    quick_add_form = Form(
        Input(type="hidden", name="view", value=view),
        Input(type="hidden", name="active_list_id", value=active_list_id),
        Input(type="hidden", name="sort", value=sort),
        (
            None
            if is_all
            else Input(type="hidden", name="list_id", value=default_target_list_id)
        ),
        Div(
            Input(
                type="text",
                name="title",
                placeholder="Add a task…",
                required=True,
                maxlength="300",
                data_testid="quick-add-title",
                cls="input input-sm input-bordered flex-1 min-w-0",
            ),
            (
                Select(
                    *[
                        Option(lst.name, value=lst.id, selected=(lst.id == default_target_list_id))
                        for lst in lists
                    ],
                    name="list_id",
                    aria_label="Target list",
                    data_testid="quick-add-list",
                    cls="select select-sm select-bordered w-36 shrink-0",
                )
                if is_all
                else None
            ),
            Button(
                "Add",
                type="submit",
                data_testid="quick-add-submit",
                cls="btn btn-primary btn-sm shrink-0",
            ),
            cls="flex flex-wrap sm:flex-nowrap items-center gap-2",
        ),
        Details(
            Summary(
                "+ Details (due date, repeat, notes)",
                data_testid="quick-add-details-toggle",
                cls="text-xs cc-muted hover:text-base-content cursor-pointer select-none pt-1 list-none",
            ),
            Div(
                Div(
                    Label("Due date", cls="text-[11px] cc-muted"),
                    Input(
                        type="date",
                        name="due_date",
                        data_testid="quick-add-due-date",
                        cls="input input-xs input-bordered w-full",
                    ),
                    cls="flex flex-col gap-1",
                ),
                Div(
                    Label("Repeat", cls="text-[11px] cc-muted"),
                    Select(
                        *[Option(lbl, value=val) for val, lbl in quick_add_freq_options],
                        name="recurrence_freq",
                        data_testid="quick-add-recurrence-freq",
                        cls="select select-xs select-bordered w-full",
                    ),
                    cls="flex flex-col gap-1",
                ),
                Div(
                    Label("Every", cls="text-[11px] cc-muted"),
                    Input(
                        type="number",
                        name="recurrence_interval",
                        value="1",
                        min="1",
                        max="365",
                        data_testid="quick-add-recurrence-interval",
                        cls="input input-xs input-bordered w-full",
                    ),
                    cls="flex flex-col gap-1",
                ),
                cls="grid grid-cols-1 sm:grid-cols-3 gap-2 pt-2",
            ),
            Textarea(
                "",
                name="notes",
                placeholder="Notes (optional)…",
                rows="2",
                data_testid="quick-add-notes",
                cls="textarea textarea-xs textarea-bordered w-full mt-2",
            ),
            cls="mt-1",
        ),
        hx_post="/tasks/items",
        hx_target="#tasks-workspace",
        hx_swap="outerHTML",
        data_testid="quick-add-form",
        cls="rounded-xl border border-base-300/70 bg-base-200/30 p-3",
    )

    # Incomplete task rows
    if incomplete_tasks:
        incomplete_el = Ul(
            *[
                task_row(
                    t,
                    view=view,
                    active_list_id=active_list_id,
                    sort=sort,
                    today=ref_today,
                    draggable=can_drag,
                )
                for t in incomplete_tasks
            ],
            id="tasks-incomplete-list",
            data_testid="tasks-incomplete-list",
            data_reorder_url=(
                f"/tasks/lists/{active_list.id}/reorder"
                if can_drag and active_list is not None
                else ""
            ),
            data_list_version=str(active_list.version) if active_list is not None else "",
            cls="flex flex-col gap-1",
        )
    else:
        incomplete_el = Div(
            P("No tasks yet. Add one above to get started.", cls="text-sm cc-muted text-center py-8"),
            id="tasks-incomplete-list",
            data_testid="tasks-incomplete-list",
            cls="rounded-xl border border-dashed border-base-300/60",
        )

    # Completed section (single-list view)
    completed_section = None
    if not is_all and active_list is not None and completed_tasks:
        completed_section = Details(
            Summary(
                Div(
                    Span(
                        f"Completed ({len(completed_tasks)})",
                        data_testid="completed-count-label",
                        cls="text-xs font-semibold uppercase tracking-wider cc-muted",
                    ),
                    Button(
                        "Delete all completed",
                        type="button",
                        hx_delete=f"/tasks/lists/{active_list.id}/completed",
                        hx_target="#tasks-workspace",
                        hx_swap="outerHTML",
                        data_testid="delete-all-completed",
                        cls="btn btn-ghost btn-xs text-error",
                    ),
                    cls="flex items-center justify-between gap-2 w-full",
                ),
                cls="cursor-pointer select-none py-2 list-none",
            ),
            Ul(
                *[
                    task_row(
                        t,
                        view=view,
                        active_list_id=active_list.id,
                        sort=sort,
                        today=ref_today,
                        draggable=False,
                    )
                    for t in completed_tasks
                ],
                data_testid="tasks-completed-list",
                cls="flex flex-col gap-1 pt-1",
            ),
            data_testid="completed-section",
            cls="border-t border-base-300/60 pt-2 mt-2",
        )

    return Div(
        tasks_sidebar(lists, view=view, active_list_id=active_list_id if not is_all else None),
        Section(
            Div(
                Div(
                    alert_el,
                    id="tasks-alert-slot",
                    data_testid="tasks-alert-slot",
                    cls="empty:hidden",
                ),
                header_section,
                quick_add_form,
                incomplete_el,
                completed_section,
                cls="cc-glass rounded-2xl p-4 sm:p-5 flex flex-col gap-4",
            ),
            id="tasks-main",
            data_testid="tasks-main",
            cls="tasks-main min-w-0",
        ),
        id="tasks-workspace",
        data_testid="tasks-workspace",
        data_view=view,
        data_active_list_id=active_list_id if not is_all else "",
        data_sort=sort,
        data_sync_fingerprint=sync_fingerprint,
        data_workspace_url=_workspace_url(view, active_list_id if not is_all else None, sort),
        cls="tasks-workspace",
    )


def scratchpad_drawer(note: ScratchpadNote, *, open_initially: bool = False):
    drawer_cls = "tasks-scratchpad-drawer" if open_initially else "tasks-scratchpad-drawer hidden"
    return Aside(
        Div(
            Div(
                Div(
                    H2("Scratchpad", cls="text-base font-semibold text-base-content"),
                    Span(
                        "Saved",
                        id="scratchpad-status",
                        data_testid="scratchpad-status",
                        data_save_state="saved",
                        role="status",
                        aria_live="polite",
                        cls="text-xs cc-muted",
                    ),
                    cls="flex items-center gap-2.5",
                ),
                Div(
                    Button(
                        "Save",
                        type="submit",
                        form="scratchpad-form",
                        id="scratchpad-save",
                        data_testid="scratchpad-save",
                        cls="btn btn-primary btn-xs",
                    ),
                    Button(
                        "✕",
                        type="button",
                        id="scratchpad-close",
                        aria_label="Collapse scratchpad",
                        title="Collapse scratchpad",
                        data_testid="scratchpad-close",
                        cls="btn btn-ghost btn-xs",
                    ),
                    cls="flex items-center gap-1.5",
                ),
                cls="flex items-center justify-between gap-2 pb-2 border-b border-base-300/60",
            ),
            Div(
                P(
                    "Scratchpad was updated in another tab.",
                    cls="text-xs font-semibold text-warning",
                ),
                Div(
                    Span("Latest saved version:", cls="text-[11px] cc-muted"),
                    Pre(
                        "",
                        id="scratchpad-server-preview",
                        data_testid="scratchpad-server-preview",
                        cls="text-xs bg-base-200/80 rounded-lg p-2 max-h-28 overflow-auto whitespace-pre-wrap break-words mt-1",
                    ),
                    cls="mt-1",
                ),
                Div(
                    Button(
                        "Load latest",
                        type="button",
                        id="scratchpad-load-latest",
                        data_testid="scratchpad-load-latest",
                        cls="btn btn-xs btn-warning",
                    ),
                    Button(
                        "Overwrite with mine",
                        type="button",
                        id="scratchpad-force-save",
                        data_testid="scratchpad-force-save",
                        cls="btn btn-xs btn-outline btn-warning",
                    ),
                    cls="flex items-center gap-2 mt-2",
                ),
                id="scratchpad-conflict",
                data_testid="scratchpad-conflict",
                role="alert",
                cls="hidden rounded-xl border border-warning/40 bg-warning/10 p-2.5 mt-2",
            ),
            Form(
                Label("Scratchpad note", fr="scratchpad-editor", cls="sr-only"),
                Textarea(
                    note.content,
                    id="scratchpad-editor",
                    name="content",
                    data_testid="scratchpad-editor",
                    data_version=str(note.version),
                    placeholder="Quick thoughts, drafts, snippets…",
                    rows="16",
                    spellcheck="true",
                    cls="textarea textarea-ghost w-full min-h-[48vh] text-sm leading-relaxed resize-y focus:outline-none focus:bg-transparent p-0 mt-2",
                ),
                P(
                    "Autosaves when you pause. Press ⌘S / Ctrl+S to save immediately.",
                    cls="text-[11px] cc-subtle mt-2",
                ),
                id="scratchpad-form",
                data_testid="scratchpad-form",
                action="/tasks/scratchpad",
                method="post",
                cls="flex flex-col flex-1",
            ),
            cls="cc-glass rounded-2xl p-4 flex flex-col h-full",
        ),
        id="scratchpad-drawer",
        data_testid="scratchpad-drawer",
        data_open_initially="true" if open_initially else "false",
        cls=drawer_cls,
    )


def tasks_page(
    lists: list[TaskList],
    *,
    view: str,
    active_list: Optional[TaskList],
    incomplete_tasks: list[TaskItem],
    completed_tasks: list[TaskItem],
    sort: str,
    scratchpad: ScratchpadNote,
    sync_fingerprint: str = "",
    scratchpad_open: bool = False,
    today: Optional[date] = None,
):
    shell_cls = "tasks-shell tasks-shell-with-scratchpad" if scratchpad_open else "tasks-shell"
    return (
        Header(
            Div(
                Div(
                    H1("Tasks", cls="cc-page-title text-4xl font-semibold text-base-content"),
                    P(
                        "Lists, due dates, recurring chores, and a quick scratchpad side-by-side.",
                        cls="text-sm cc-muted",
                    ),
                    cls="space-y-1",
                ),
                Div(
                    Button(
                        "Scratchpad",
                        type="button",
                        id="scratchpad-toggle",
                        data_testid="scratchpad-toggle",
                        aria_expanded="true" if scratchpad_open else "false",
                        cls="btn btn-sm btn-outline gap-2",
                    ),
                    cls="flex items-center gap-2 self-start sm:self-end",
                ),
                cls="flex flex-col gap-4 sm:flex-row sm:items-end sm:justify-between",
            ),
        ),
        Div(
            tasks_workspace(
                lists,
                view=view,
                active_list=active_list,
                incomplete_tasks=incomplete_tasks,
                completed_tasks=completed_tasks,
                sort=sort,
                sync_fingerprint=sync_fingerprint,
                today=today,
            ),
            scratchpad_drawer(scratchpad, open_initially=scratchpad_open),
            id="tasks-shell",
            data_testid="tasks-shell",
            cls=shell_cls,
        ),
    )
