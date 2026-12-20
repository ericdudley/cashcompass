from __future__ import annotations

from typing import Optional

from fasthtml.common import *
from starlette.responses import JSONResponse, RedirectResponse

from src.modules.tasks.components import (
    task_row,
    task_row_edit,
    tasks_page,
    tasks_workspace,
)
from src.modules.tasks.models import (
    VALID_ALL_SORT_MODES,
    VALID_SORT_MODES,
    TaskNotFoundError,
    TaskValidationError,
    VersionConflictError,
)
from src.modules.tasks.service import TasksService


def _parse_int(raw: Optional[str]) -> Optional[int]:
    if raw is None or raw == "":
        return None
    try:
        return int(raw)
    except (TypeError, ValueError):
        return None


def _parse_bool(raw: Optional[str]) -> bool:
    return str(raw or "").strip().lower() in ("1", "true", "yes", "on")


def _wants_json(req: Request) -> bool:
    accept = (req.headers.get("accept") or "").lower()
    return "application/json" in accept and "text/html" not in accept


def _resolve_workspace_state(
    svc: TasksService,
    *,
    view: Optional[str] = None,
    list_id: Optional[str] = None,
    sort: Optional[str] = None,
):
    lists = svc.get_lists()
    if view == "all":
        effective_sort = sort if sort in VALID_ALL_SORT_MODES else "due_date"
        incomplete = svc.get_all_incomplete_tasks(sort_mode=effective_sort)
        return lists, "all", None, incomplete, [], effective_sort

    active_list = None
    if list_id:
        active_list = next((lst for lst in lists if lst.id == list_id), None)
    if active_list is None:
        active_list = lists[0]

    effective_sort = sort if sort in VALID_SORT_MODES else active_list.sort_mode
    incomplete = svc.get_tasks_for_list(active_list.id, completed=False, sort_mode=effective_sort)
    completed = svc.get_tasks_for_list(active_list.id, completed=True, sort_mode=effective_sort)
    return lists, "list", active_list, incomplete, completed, effective_sort


def _render_workspace_response(
    svc: TasksService,
    *,
    view: Optional[str] = None,
    list_id: Optional[str] = None,
    sort: Optional[str] = None,
    alert_message: str = "",
    alert_kind: str = "",
    status_code: int = 200,
    notify_mutation: bool = False,
):
    lists, eff_view, active_list, incomplete, completed, eff_sort = _resolve_workspace_state(
        svc,
        view=view,
        list_id=list_id,
        sort=sort,
    )
    sync = svc.get_sync_state()
    frag = tasks_workspace(
        lists,
        view=eff_view,
        active_list=active_list,
        incomplete_tasks=incomplete,
        completed_tasks=completed,
        sort=eff_sort,
        sync_fingerprint=sync["tasks_fingerprint"],
        alert_message=alert_message,
        alert_kind=alert_kind,
    )
    headers = {}
    if notify_mutation:
        headers["HX-Trigger"] = "tasksMutated"
    return HTMLResponse(to_xml(frag), status_code=status_code, headers=headers)


def register(rt, svc: TasksService, render_page):
    @rt("/scratchpad", methods=["GET"])
    def legacy_scratchpad_redirect():
        return RedirectResponse("/tasks?scratchpad=open", status_code=302)

    @rt("/tasks", methods=["GET"])
    def get_tasks_page(
        view: str = "",
        list: str = "",
        sort: str = "",
        scratchpad: str = "",
    ):
        lists, eff_view, active_list, incomplete, completed, eff_sort = _resolve_workspace_state(
            svc,
            view=view or None,
            list_id=list or None,
            sort=sort or None,
        )
        note = svc.get_scratchpad()
        sync = svc.get_sync_state()
        scratchpad_open = scratchpad.lower() in ("open", "1", "true")
        return render_page(
            "tasks",
            *tasks_page(
                lists,
                view=eff_view,
                active_list=active_list,
                incomplete_tasks=incomplete,
                completed_tasks=completed,
                sort=eff_sort,
                scratchpad=note,
                sync_fingerprint=sync["tasks_fingerprint"],
                scratchpad_open=scratchpad_open,
            ),
        )

    @rt("/tasks/workspace", methods=["GET"])
    def get_tasks_workspace(view: str = "", list: str = "", sort: str = ""):
        return _render_workspace_response(
            svc,
            view=view or None,
            list_id=list or None,
            sort=sort or None,
        )

    @rt("/tasks/sync-state", methods=["GET"])
    def get_sync_state():
        return JSONResponse(svc.get_sync_state())

    # ---- Scratchpad endpoints ----

    @rt("/tasks/scratchpad", methods=["GET"])
    def get_scratchpad():
        note = svc.get_scratchpad()
        return JSONResponse(
            {
                "content": note.content,
                "version": note.version,
                "updated_at": note.updated_at,
            }
        )

    @rt("/tasks/scratchpad", methods=["PUT"])
    async def put_scratchpad(req: Request):
        form = await req.form()
        content = form.get("content", "")
        if not isinstance(content, str):
            return JSONResponse({"error": "content must be a string"}, status_code=400)
        expected_version = _parse_int(form.get("expected_version"))
        force = _parse_bool(form.get("force"))
        try:
            note = svc.save_scratchpad(
                content,
                expected_version=expected_version,
                force=force,
            )
            return JSONResponse(
                {
                    "status": "saved",
                    "content": note.content,
                    "version": note.version,
                    "updated_at": note.updated_at,
                }
            )
        except VersionConflictError as exc:
            latest = exc.current
            return JSONResponse(
                {
                    "status": "conflict",
                    "current": {
                        "content": latest.content,
                        "version": latest.version,
                        "updated_at": latest.updated_at,
                    },
                },
                status_code=409,
            )

    @rt("/tasks/scratchpad", methods=["POST"])
    async def post_scratchpad(req: Request):
        form = await req.form()
        content = form.get("content", "")
        if not isinstance(content, str):
            return Response("content must be a string", status_code=400)
        svc.save_scratchpad(content, force=True)
        return RedirectResponse("/tasks?scratchpad=open", status_code=303)

    # ---- List endpoints ----

    @rt("/tasks/lists", methods=["POST"])
    async def post_list(req: Request):
        form = await req.form()
        name = str(form.get("name", ""))
        try:
            created = svc.create_list(name)
            return _render_workspace_response(
                svc,
                view="list",
                list_id=created.id,
                notify_mutation=True,
            )
        except TaskValidationError as exc:
            return _render_workspace_response(
                svc,
                alert_message=str(exc),
                alert_kind="error",
                status_code=422,
            )

    @rt("/tasks/lists/{list_id}", methods=["PUT"])
    async def put_list(req: Request, list_id: str):
        form = await req.form()
        name = form.get("name")
        sort_mode = form.get("sort_mode")
        expected_version = _parse_int(form.get("expected_version"))
        force = _parse_bool(form.get("force"))
        try:
            updated = svc.update_list(
                list_id,
                name=str(name) if name is not None else None,
                sort_mode=str(sort_mode) if sort_mode is not None else None,
                expected_version=expected_version,
                force=force,
            )
            return _render_workspace_response(
                svc,
                view="list",
                list_id=updated.id,
                sort=updated.sort_mode,
                notify_mutation=True,
            )
        except VersionConflictError:
            return _render_workspace_response(
                svc,
                view="list",
                list_id=list_id,
                alert_message="This list was modified in another tab. Reloaded the latest version.",
                alert_kind="conflict",
                status_code=409,
            )
        except (TaskValidationError, TaskNotFoundError) as exc:
            return _render_workspace_response(
                svc,
                view="list",
                list_id=list_id,
                alert_message=str(exc),
                alert_kind="error",
                status_code=422,
            )

    @rt("/tasks/lists/{list_id}", methods=["DELETE"])
    async def delete_list(req: Request, list_id: str):
        form = await req.form()
        expected_version = _parse_int(form.get("expected_version") or req.query_params.get("expected_version"))
        force = _parse_bool(form.get("force") or req.query_params.get("force"))
        try:
            svc.delete_list(list_id, expected_version=expected_version, force=force)
            return _render_workspace_response(svc, view="list", notify_mutation=True)
        except VersionConflictError:
            return _render_workspace_response(
                svc,
                view="list",
                list_id=list_id,
                alert_message="This list was modified in another tab before deleting.",
                alert_kind="conflict",
                status_code=409,
            )
        except (TaskValidationError, TaskNotFoundError) as exc:
            return _render_workspace_response(
                svc,
                view="list",
                list_id=list_id,
                alert_message=str(exc),
                alert_kind="error",
                status_code=422,
            )

    @rt("/tasks/lists/{list_id}/reorder", methods=["POST"])
    async def post_reorder(req: Request, list_id: str):
        content_type = (req.headers.get("content-type") or "").lower()
        if "application/json" in content_type:
            payload = await req.json()
            task_ids = payload.get("task_ids", [])
            expected_version = _parse_int(str(payload.get("expected_version", "")))
            force = bool(payload.get("force", False))
        else:
            form = await req.form()
            raw_ids = form.getlist("task_ids")
            if len(raw_ids) == 1 and "," in str(raw_ids[0]):
                task_ids = [x.strip() for x in str(raw_ids[0]).split(",") if x.strip()]
            else:
                task_ids = [str(x) for x in raw_ids]
            expected_version = _parse_int(form.get("expected_version"))
            force = _parse_bool(form.get("force"))

        try:
            updated = svc.reorder_tasks(
                list_id,
                task_ids,
                expected_version=expected_version,
                force=force,
            )
            sync = svc.get_sync_state()
            return JSONResponse(
                {
                    "status": "ok",
                    "list_version": updated.version,
                    "tasks_fingerprint": sync["tasks_fingerprint"],
                }
            )
        except VersionConflictError as exc:
            return JSONResponse(
                {
                    "status": "conflict",
                    "current_version": exc.current_version,
                },
                status_code=409,
            )
        except TaskNotFoundError as exc:
            return JSONResponse({"error": str(exc)}, status_code=404)

    @rt("/tasks/lists/{list_id}/completed", methods=["DELETE"])
    def delete_completed(list_id: str):
        try:
            svc.delete_completed_in_list(list_id)
            return _render_workspace_response(
                svc,
                view="list",
                list_id=list_id,
                notify_mutation=True,
            )
        except TaskNotFoundError as exc:
            return _render_workspace_response(
                svc,
                alert_message=str(exc),
                alert_kind="error",
                status_code=404,
            )

    # ---- Task item endpoints ----

    @rt("/tasks/items", methods=["POST"])
    async def post_item(req: Request):
        form = await req.form()
        view = str(form.get("view", "list")) or "list"
        active_list_id = str(form.get("active_list_id", "")) or None
        sort = str(form.get("sort", "")) or None
        list_id = str(form.get("list_id", "")) or active_list_id
        if not list_id:
            list_id = svc.get_lists()[0].id
        title = str(form.get("title", ""))
        notes = str(form.get("notes", ""))
        due_date = str(form.get("due_date", "")) or None
        recurrence_freq = str(form.get("recurrence_freq", "")) or None
        recurrence_interval = form.get("recurrence_interval", "1")

        try:
            svc.create_task(
                list_id=list_id,
                title=title,
                notes=notes,
                due_date=due_date,
                recurrence_freq=recurrence_freq,
                recurrence_interval=recurrence_interval,
            )
            return _render_workspace_response(
                svc,
                view=view,
                list_id=active_list_id or list_id,
                sort=sort,
                notify_mutation=True,
            )
        except (TaskValidationError, TaskNotFoundError) as exc:
            return _render_workspace_response(
                svc,
                view=view,
                list_id=active_list_id or list_id,
                sort=sort,
                alert_message=str(exc),
                alert_kind="error",
                status_code=422,
            )

    @rt("/tasks/items/{task_id}", methods=["GET"])
    def get_item(task_id: str, view: str = "list", list_id: str = "", sort: str = "manual"):
        task = svc.get_task(task_id)
        if task is None:
            return Response("Task not found", status_code=404)
        draggable = (view != "all") and sort == "manual"
        return task_row(
            task,
            view=view,
            active_list_id=list_id or task.list_id,
            sort=sort,
            draggable=draggable,
        )

    @rt("/tasks/items/{task_id}/edit", methods=["GET"])
    def get_item_edit(task_id: str, view: str = "list", list_id: str = "", sort: str = "manual"):
        task = svc.get_task(task_id)
        if task is None:
            return Response("Task not found", status_code=404)
        lists = svc.get_lists()
        return task_row_edit(
            task,
            lists,
            view=view,
            active_list_id=list_id or task.list_id,
            sort=sort,
        )

    @rt("/tasks/items/{task_id}", methods=["PUT"])
    async def put_item(req: Request, task_id: str):
        form = await req.form()
        view = str(form.get("view", "list")) or "list"
        active_list_id = str(form.get("active_list_id", "")) or None
        sort = str(form.get("sort", "manual")) or "manual"
        list_id = str(form.get("list_id", "")) or None
        title = str(form.get("title", ""))
        notes = str(form.get("notes", ""))
        due_date = str(form.get("due_date", "")) or None
        recurrence_freq = str(form.get("recurrence_freq", "")) or None
        recurrence_interval = form.get("recurrence_interval", "1")
        expected_version = _parse_int(form.get("expected_version"))
        force = _parse_bool(form.get("force"))

        try:
            updated = svc.update_task(
                task_id,
                list_id=list_id,
                title=title,
                notes=notes,
                due_date=due_date,
                recurrence_freq=recurrence_freq,
                recurrence_interval=recurrence_interval,
                expected_version=expected_version,
                force=force,
            )
            if _wants_json(req):
                return JSONResponse(
                    {
                        "status": "saved",
                        "id": updated.id,
                        "version": updated.version,
                    }
                )
            return _render_workspace_response(
                svc,
                view=view,
                list_id=active_list_id or updated.list_id,
                sort=sort,
                notify_mutation=True,
            )
        except VersionConflictError as exc:
            latest = exc.current
            if _wants_json(req):
                return JSONResponse(
                    {
                        "status": "conflict",
                        "current_version": exc.current_version,
                        "current": {
                            "id": latest.id,
                            "title": latest.title,
                            "notes": latest.notes,
                            "due_date": latest.due_date,
                            "version": latest.version,
                        },
                    },
                    status_code=409,
                )
            lists = svc.get_lists()
            edit_frag = task_row_edit(
                latest,
                lists,
                view=view,
                active_list_id=active_list_id or latest.list_id,
                sort=sort,
                conflict_server_task=latest,
                draft_title=title,
                draft_notes=notes,
                draft_due_date=due_date or "",
                draft_recurrence_freq=recurrence_freq or "",
                draft_recurrence_interval=_parse_int(str(recurrence_interval)) or 1,
                draft_list_id=list_id or latest.list_id,
            )
            return HTMLResponse(
                to_xml(edit_frag),
                status_code=409,
                headers={"HX-Retarget": f"#task-row-{task_id}", "HX-Reswap": "outerHTML"},
            )
        except (TaskValidationError, TaskNotFoundError) as exc:
            existing = svc.get_task(task_id)
            if existing is None:
                return _render_workspace_response(
                    svc,
                    view=view,
                    list_id=active_list_id,
                    sort=sort,
                    alert_message=str(exc),
                    alert_kind="error",
                    status_code=404,
                )
            lists = svc.get_lists()
            edit_frag = task_row_edit(
                existing,
                lists,
                view=view,
                active_list_id=active_list_id or existing.list_id,
                sort=sort,
                error_message=str(exc),
                draft_title=title,
                draft_notes=notes,
                draft_due_date=due_date or "",
                draft_recurrence_freq=recurrence_freq or "",
                draft_recurrence_interval=_parse_int(str(recurrence_interval)) or 1,
                draft_list_id=list_id or existing.list_id,
            )
            return HTMLResponse(
                to_xml(edit_frag),
                status_code=422,
                headers={"HX-Retarget": f"#task-row-{task_id}", "HX-Reswap": "outerHTML"},
            )

    @rt("/tasks/items/{task_id}/toggle", methods=["POST"])
    async def post_toggle_item(req: Request, task_id: str):
        form = await req.form()
        view = str(form.get("view", "list")) or "list"
        active_list_id = str(form.get("list_id", "")) or None
        sort = str(form.get("sort", "")) or None
        expected_version = _parse_int(form.get("expected_version"))
        force = _parse_bool(form.get("force"))

        try:
            updated, spawned = svc.toggle_task(
                task_id,
                expected_version=expected_version,
                force=force,
            )
            if _wants_json(req):
                return JSONResponse(
                    {
                        "status": "ok",
                        "completed": updated.completed,
                        "version": updated.version,
                        "spawned_id": spawned.id if spawned else None,
                        "spawned_due_date": spawned.due_date if spawned else None,
                    }
                )
            return _render_workspace_response(
                svc,
                view=view,
                list_id=active_list_id or updated.list_id,
                sort=sort,
                notify_mutation=True,
            )
        except VersionConflictError as exc:
            if _wants_json(req):
                return JSONResponse(
                    {"status": "conflict", "current_version": exc.current_version},
                    status_code=409,
                )
            return _render_workspace_response(
                svc,
                view=view,
                list_id=active_list_id,
                sort=sort,
                alert_message="That task changed in another tab. Refreshed with the latest state.",
                alert_kind="conflict",
                status_code=409,
            )
        except TaskNotFoundError:
            return _render_workspace_response(
                svc,
                view=view,
                list_id=active_list_id,
                sort=sort,
                alert_message="That task was already deleted in another tab.",
                alert_kind="conflict",
                status_code=409,
            )

    @rt("/tasks/items/{task_id}", methods=["DELETE"])
    async def delete_item(req: Request, task_id: str):
        form = await req.form()
        view = str(form.get("view") or req.query_params.get("view") or "list")
        active_list_id = str(form.get("list_id") or req.query_params.get("list_id") or "") or None
        sort = str(form.get("sort") or req.query_params.get("sort") or "") or None
        expected_version = _parse_int(form.get("expected_version") or req.query_params.get("expected_version"))
        force = _parse_bool(form.get("force") or req.query_params.get("force"))

        try:
            svc.delete_task(task_id, expected_version=expected_version, force=force)
            return _render_workspace_response(
                svc,
                view=view,
                list_id=active_list_id,
                sort=sort,
                notify_mutation=True,
            )
        except VersionConflictError:
            return _render_workspace_response(
                svc,
                view=view,
                list_id=active_list_id,
                sort=sort,
                alert_message="That task was updated in another tab before deleting. Refreshed latest state.",
                alert_kind="conflict",
                status_code=409,
            )
        except TaskNotFoundError:
            return _render_workspace_response(
                svc,
                view=view,
                list_id=active_list_id,
                sort=sort,
                notify_mutation=True,
            )
