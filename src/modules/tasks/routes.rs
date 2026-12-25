use std::collections::HashMap;

use axum::body::Bytes;
use axum::extract::{Path, Query, State};
use axum::http::{header, HeaderMap, HeaderName, HeaderValue, StatusCode};
use axum::response::{Html, IntoResponse, Redirect, Response};
use axum::routing::{delete, get, post, put};
use axum::{Json, Router};
use rusqlite::Connection;
use serde::Deserialize;
use serde_json::json;

use crate::modules::tasks::components::{
    task_row, task_row_edit, tasks_page, tasks_workspace, TaskEditDraft,
};
use crate::modules::tasks::models::{
    TaskItem, TaskList, TasksError, VALID_ALL_SORT_MODES, VALID_SORT_MODES,
};
use crate::modules::tasks::service::TasksService;
use crate::platform::dates::local_today;
use crate::platform::error::AppError;
use crate::platform::layout::page_layout;
use crate::AppState;

fn parse_int(raw: Option<&str>) -> Option<i64> {
    raw.map(str::trim)
        .filter(|s| !s.is_empty())
        .and_then(|s| s.parse::<i64>().ok())
}

fn parse_bool(raw: Option<&str>) -> bool {
    matches!(
        raw.map(|s| s.trim().to_lowercase()).as_deref(),
        Some("1" | "true" | "yes" | "on")
    )
}

fn wants_json(headers: &HeaderMap) -> bool {
    let accept = headers
        .get(header::ACCEPT)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_lowercase();
    accept.contains("application/json") && !accept.contains("text/html")
}

fn parse_form_pairs(bytes: &Bytes) -> Vec<(String, String)> {
    if bytes.is_empty() {
        return Vec::new();
    }
    serde_urlencoded::from_bytes::<Vec<(String, String)>>(bytes).unwrap_or_default()
}

fn form_get<'a>(pairs: &'a [(String, String)], key: &str) -> Option<&'a str> {
    pairs
        .iter()
        .find(|(k, _)| k == key)
        .map(|(_, v)| v.as_str())
}

fn form_get_all<'a>(pairs: &'a [(String, String)], key: &str) -> Vec<&'a str> {
    pairs
        .iter()
        .filter(|(k, _)| k == key)
        .map(|(_, v)| v.as_str())
        .collect()
}

struct WorkspaceState {
    lists: Vec<TaskList>,
    view: String,
    active_list: Option<TaskList>,
    incomplete: Vec<TaskItem>,
    completed: Vec<TaskItem>,
    sort: String,
    sync_fingerprint: String,
}

fn resolve_workspace_state(
    conn: &mut Connection,
    view: Option<&str>,
    list_id: Option<&str>,
    sort: Option<&str>,
) -> Result<WorkspaceState, TasksError> {
    let lists = TasksService::get_lists(conn)?;
    let sync = TasksService::get_sync_state(conn)?;

    if view == Some("all") {
        let eff_sort = match sort {
            Some(s) if VALID_ALL_SORT_MODES.contains(&s) => s.to_string(),
            _ => "due_date".to_string(),
        };
        let incomplete = TasksService::get_all_incomplete_tasks(conn, &eff_sort)?;
        return Ok(WorkspaceState {
            lists,
            view: "all".to_string(),
            active_list: None,
            incomplete,
            completed: Vec::new(),
            sort: eff_sort,
            sync_fingerprint: sync.tasks_fingerprint,
        });
    }

    let active_list = list_id
        .filter(|s| !s.is_empty())
        .and_then(|lid| lists.iter().find(|l| l.id == lid).cloned())
        .unwrap_or_else(|| lists[0].clone());

    let eff_sort = match sort {
        Some(s) if VALID_SORT_MODES.contains(&s) => s.to_string(),
        _ => active_list.sort_mode.clone(),
    };
    let incomplete =
        TasksService::get_tasks_for_list(conn, &active_list.id, false, Some(&eff_sort))?;
    let completed = TasksService::get_tasks_for_list(conn, &active_list.id, true, Some(&eff_sort))?;

    Ok(WorkspaceState {
        lists,
        view: "list".to_string(),
        active_list: Some(active_list),
        incomplete,
        completed,
        sort: eff_sort,
        sync_fingerprint: sync.tasks_fingerprint,
    })
}

fn workspace_html_response(
    ws: &WorkspaceState,
    alert_message: &str,
    alert_kind: &str,
    status: StatusCode,
    notify_mutation: bool,
) -> Response {
    let markup = tasks_workspace(
        &ws.lists,
        &ws.view,
        ws.active_list.as_ref(),
        &ws.incomplete,
        &ws.completed,
        &ws.sort,
        &ws.sync_fingerprint,
        alert_message,
        alert_kind,
        Some(local_today()),
    );
    let mut resp = (status, Html(markup.into_string())).into_response();
    if notify_mutation {
        resp.headers_mut().insert(
            HeaderName::from_static("hx-trigger"),
            HeaderValue::from_static("tasksMutated"),
        );
    }
    resp
}

fn map_db_err(err: TasksError) -> AppError {
    match err {
        TasksError::Db(e) => AppError::Db(e),
        TasksError::Platform(e) => e,
        TasksError::Validation(m) => AppError::Validation(m),
        TasksError::NotFound(m) => AppError::NotFound(m),
        TasksError::Conflict(_) => AppError::Internal("unhandled conflict".to_string()),
    }
}

#[derive(Deserialize, Default)]
struct TasksPageQuery {
    #[serde(default)]
    view: String,
    #[serde(default)]
    list: String,
    #[serde(default)]
    sort: String,
    #[serde(default)]
    scratchpad: String,
}

#[derive(Deserialize, Default)]
struct ItemQuery {
    #[serde(default)]
    view: String,
    #[serde(default)]
    list_id: String,
    #[serde(default)]
    sort: String,
}

async fn legacy_scratchpad_redirect() -> Redirect {
    Redirect::temporary("/tasks?scratchpad=open")
}

async fn get_tasks_page(
    State(state): State<AppState>,
    Query(q): Query<TasksPageQuery>,
) -> Result<Response, AppError> {
    let (ws, note) = state
        .db
        .run(move |conn| {
            let ws = resolve_workspace_state(
                conn,
                (!q.view.is_empty()).then_some(q.view.as_str()),
                (!q.list.is_empty()).then_some(q.list.as_str()),
                (!q.sort.is_empty()).then_some(q.sort.as_str()),
            )
            .map_err(map_db_err)?;
            let note = TasksService::get_scratchpad(conn).map_err(map_db_err)?;
            Ok((ws, note))
        })
        .await?;

    let scratchpad_open = matches!(q.scratchpad.to_lowercase().as_str(), "open" | "1" | "true");
    let tasks_mod = state.registry.get("tasks");
    let content = tasks_page(
        &ws.lists,
        &ws.view,
        ws.active_list.as_ref(),
        &ws.incomplete,
        &ws.completed,
        &ws.sort,
        &note,
        &ws.sync_fingerprint,
        scratchpad_open,
        Some(local_today()),
    );
    let full = page_layout(&state.registry, tasks_mod, "tasks", content, None);
    Ok(Html(full.into_string()).into_response())
}

async fn get_tasks_workspace(
    State(state): State<AppState>,
    Query(q): Query<TasksPageQuery>,
) -> Result<Response, AppError> {
    let ws = state
        .db
        .run(move |conn| {
            resolve_workspace_state(
                conn,
                (!q.view.is_empty()).then_some(q.view.as_str()),
                (!q.list.is_empty()).then_some(q.list.as_str()),
                (!q.sort.is_empty()).then_some(q.sort.as_str()),
            )
            .map_err(map_db_err)
        })
        .await?;

    Ok(workspace_html_response(&ws, "", "", StatusCode::OK, false))
}

async fn get_sync_state(State(state): State<AppState>) -> Result<Response, AppError> {
    let sync = state
        .db
        .run(|conn| TasksService::get_sync_state(conn).map_err(map_db_err))
        .await?;
    Ok(Json(sync).into_response())
}

// ---- Scratchpad ----

async fn get_scratchpad(State(state): State<AppState>) -> Result<Response, AppError> {
    let note = state
        .db
        .run(|conn| TasksService::get_scratchpad(conn).map_err(map_db_err))
        .await?;
    Ok(Json(json!({
        "content": note.content,
        "version": note.version,
        "updated_at": note.updated_at,
    }))
    .into_response())
}

async fn put_scratchpad(State(state): State<AppState>, body: Bytes) -> Result<Response, AppError> {
    let pairs = parse_form_pairs(&body);
    let content = form_get(&pairs, "content").unwrap_or("").to_string();
    let expected_version = parse_int(form_get(&pairs, "expected_version"));
    let force = parse_bool(form_get(&pairs, "force"));

    let result = state
        .db
        .run(move |conn| {
            Ok(TasksService::save_scratchpad(
                conn,
                &content,
                expected_version,
                force,
            ))
        })
        .await?;

    match result {
        Ok(note) => Ok(Json(json!({
            "status": "saved",
            "content": note.content,
            "version": note.version,
            "updated_at": note.updated_at,
        }))
        .into_response()),
        Err(TasksError::Conflict(info)) if info.current_scratchpad.is_some() => {
            let latest = info.current_scratchpad.unwrap();
            Ok((
                StatusCode::CONFLICT,
                Json(json!({
                    "status": "conflict",
                    "current": {
                        "content": latest.content,
                        "version": latest.version,
                        "updated_at": latest.updated_at,
                    }
                })),
            )
                .into_response())
        }
        Err(err) => Err(map_db_err(err)),
    }
}

async fn post_scratchpad(State(state): State<AppState>, body: Bytes) -> Result<Response, AppError> {
    let pairs = parse_form_pairs(&body);
    let content = form_get(&pairs, "content").unwrap_or("").to_string();

    state
        .db
        .run(move |conn| {
            TasksService::save_scratchpad(conn, &content, None, true).map_err(map_db_err)?;
            Ok(())
        })
        .await?;

    Ok(Redirect::to("/tasks?scratchpad=open").into_response())
}

// ---- Lists ----

async fn post_list(State(state): State<AppState>, body: Bytes) -> Result<Response, AppError> {
    let pairs = parse_form_pairs(&body);
    let name = form_get(&pairs, "name").unwrap_or("").to_string();

    let (ws, alert_msg, alert_kind, status, notify) = state
        .db
        .run(move |conn| match TasksService::create_list(conn, &name) {
            Ok(created) => {
                let ws = resolve_workspace_state(conn, Some("list"), Some(&created.id), None)
                    .map_err(map_db_err)?;
                Ok((ws, String::new(), String::new(), StatusCode::OK, true))
            }
            Err(TasksError::Validation(msg)) => {
                let ws = resolve_workspace_state(conn, None, None, None).map_err(map_db_err)?;
                Ok((
                    ws,
                    msg,
                    "error".to_string(),
                    StatusCode::UNPROCESSABLE_ENTITY,
                    false,
                ))
            }
            Err(err) => Err(map_db_err(err)),
        })
        .await?;

    Ok(workspace_html_response(
        &ws,
        &alert_msg,
        &alert_kind,
        status,
        notify,
    ))
}

async fn put_list(
    State(state): State<AppState>,
    Path(list_id): Path<String>,
    body: Bytes,
) -> Result<Response, AppError> {
    let pairs = parse_form_pairs(&body);
    let name = form_get(&pairs, "name").map(str::to_string);
    let sort_mode = form_get(&pairs, "sort_mode").map(str::to_string);
    let expected_version = parse_int(form_get(&pairs, "expected_version"));
    let force = parse_bool(form_get(&pairs, "force"));

    let (ws, alert_msg, alert_kind, status, notify) = state
        .db
        .run(move |conn| {
            match TasksService::update_list(
                conn,
                &list_id,
                name.as_deref(),
                sort_mode.as_deref(),
                expected_version,
                force,
            ) {
                Ok(updated) => {
                    let ws = resolve_workspace_state(
                        conn,
                        Some("list"),
                        Some(&updated.id),
                        Some(&updated.sort_mode),
                    )
                    .map_err(map_db_err)?;
                    Ok((ws, String::new(), String::new(), StatusCode::OK, true))
                }
                Err(TasksError::Conflict(_)) => {
                    let ws = resolve_workspace_state(conn, Some("list"), Some(&list_id), None)
                        .map_err(map_db_err)?;
                    Ok((
                        ws,
                        "This list was modified in another tab. Reloaded the latest version."
                            .to_string(),
                        "conflict".to_string(),
                        StatusCode::CONFLICT,
                        false,
                    ))
                }
                Err(TasksError::Validation(msg) | TasksError::NotFound(msg)) => {
                    let ws = resolve_workspace_state(conn, Some("list"), Some(&list_id), None)
                        .map_err(map_db_err)?;
                    Ok((
                        ws,
                        msg,
                        "error".to_string(),
                        StatusCode::UNPROCESSABLE_ENTITY,
                        false,
                    ))
                }
                Err(err) => Err(map_db_err(err)),
            }
        })
        .await?;

    Ok(workspace_html_response(
        &ws,
        &alert_msg,
        &alert_kind,
        status,
        notify,
    ))
}

async fn delete_list(
    State(state): State<AppState>,
    Path(list_id): Path<String>,
    Query(query): Query<HashMap<String, String>>,
    body: Bytes,
) -> Result<Response, AppError> {
    let pairs = parse_form_pairs(&body);
    let expected_version = parse_int(
        form_get(&pairs, "expected_version")
            .or_else(|| query.get("expected_version").map(String::as_str)),
    );
    let force =
        parse_bool(form_get(&pairs, "force").or_else(|| query.get("force").map(String::as_str)));

    let (ws, alert_msg, alert_kind, status, notify) = state
        .db
        .run(
            move |conn| match TasksService::delete_list(conn, &list_id, expected_version, force) {
                Ok(()) => {
                    let ws = resolve_workspace_state(conn, Some("list"), None, None)
                        .map_err(map_db_err)?;
                    Ok((ws, String::new(), String::new(), StatusCode::OK, true))
                }
                Err(TasksError::Conflict(_)) => {
                    let ws = resolve_workspace_state(conn, Some("list"), Some(&list_id), None)
                        .map_err(map_db_err)?;
                    Ok((
                        ws,
                        "This list was modified in another tab before deleting.".to_string(),
                        "conflict".to_string(),
                        StatusCode::CONFLICT,
                        false,
                    ))
                }
                Err(TasksError::Validation(msg) | TasksError::NotFound(msg)) => {
                    let ws = resolve_workspace_state(conn, Some("list"), Some(&list_id), None)
                        .map_err(map_db_err)?;
                    Ok((
                        ws,
                        msg,
                        "error".to_string(),
                        StatusCode::UNPROCESSABLE_ENTITY,
                        false,
                    ))
                }
                Err(err) => Err(map_db_err(err)),
            },
        )
        .await?;

    Ok(workspace_html_response(
        &ws,
        &alert_msg,
        &alert_kind,
        status,
        notify,
    ))
}

#[derive(Deserialize)]
struct ReorderJsonPayload {
    #[serde(default)]
    task_ids: Vec<String>,
    #[serde(default)]
    expected_version: Option<i64>,
    #[serde(default)]
    force: bool,
}

async fn post_reorder(
    State(state): State<AppState>,
    Path(list_id): Path<String>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Response, AppError> {
    let content_type = headers
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_lowercase();

    let (task_ids, expected_version, force) = if content_type.contains("application/json") {
        let payload: ReorderJsonPayload = serde_json::from_slice(&body)
            .map_err(|e| AppError::Validation(format!("Invalid JSON payload: {e}")))?;
        (payload.task_ids, payload.expected_version, payload.force)
    } else {
        let pairs = parse_form_pairs(&body);
        let raw_ids = form_get_all(&pairs, "task_ids");
        let ids = if raw_ids.len() == 1 && raw_ids[0].contains(',') {
            raw_ids[0]
                .split(',')
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect()
        } else {
            raw_ids.into_iter().map(str::to_string).collect()
        };
        let expected_version = parse_int(form_get(&pairs, "expected_version"));
        let force = parse_bool(form_get(&pairs, "force"));
        (ids, expected_version, force)
    };

    let result = state
        .db
        .run(move |conn| {
            match TasksService::reorder_tasks(conn, &list_id, &task_ids, expected_version, force) {
                Ok(updated) => {
                    let sync = TasksService::get_sync_state(conn).map_err(map_db_err)?;
                    Ok(Ok((updated.version, sync.tasks_fingerprint)))
                }
                Err(err) => Ok(Err(err)),
            }
        })
        .await?;

    match result {
        Ok((list_version, fingerprint)) => Ok(Json(json!({
            "status": "ok",
            "list_version": list_version,
            "tasks_fingerprint": fingerprint,
        }))
        .into_response()),
        Err(TasksError::Conflict(info)) => Ok((
            StatusCode::CONFLICT,
            Json(json!({
                "status": "conflict",
                "current_version": info.current_version,
            })),
        )
            .into_response()),
        Err(TasksError::NotFound(msg)) => {
            Ok((StatusCode::NOT_FOUND, Json(json!({ "error": msg }))).into_response())
        }
        Err(err) => Err(map_db_err(err)),
    }
}

async fn delete_completed(
    State(state): State<AppState>,
    Path(list_id): Path<String>,
) -> Result<Response, AppError> {
    let (ws, alert_msg, alert_kind, status, notify) = state
        .db
        .run(
            move |conn| match TasksService::delete_completed_in_list(conn, &list_id) {
                Ok(_) => {
                    let ws = resolve_workspace_state(conn, Some("list"), Some(&list_id), None)
                        .map_err(map_db_err)?;
                    Ok((ws, String::new(), String::new(), StatusCode::OK, true))
                }
                Err(TasksError::NotFound(msg)) => {
                    let ws = resolve_workspace_state(conn, None, None, None).map_err(map_db_err)?;
                    Ok((ws, msg, "error".to_string(), StatusCode::NOT_FOUND, false))
                }
                Err(err) => Err(map_db_err(err)),
            },
        )
        .await?;

    Ok(workspace_html_response(
        &ws,
        &alert_msg,
        &alert_kind,
        status,
        notify,
    ))
}

// ---- Task items ----

async fn post_item(State(state): State<AppState>, body: Bytes) -> Result<Response, AppError> {
    let pairs = parse_form_pairs(&body);
    let view = form_get(&pairs, "view")
        .filter(|s| !s.is_empty())
        .unwrap_or("list")
        .to_string();
    let active_list_id = form_get(&pairs, "active_list_id")
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    let sort = form_get(&pairs, "sort")
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    let list_id = form_get(&pairs, "list_id")
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .or_else(|| active_list_id.clone());
    let title = form_get(&pairs, "title").unwrap_or("").to_string();
    let notes = form_get(&pairs, "notes").unwrap_or("").to_string();
    let due_date = form_get(&pairs, "due_date")
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    let recurrence_freq = form_get(&pairs, "recurrence_freq")
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    let recurrence_interval = form_get(&pairs, "recurrence_interval")
        .unwrap_or("1")
        .to_string();
    let today = local_today();

    let (ws, alert_msg, alert_kind, status, notify) = state
        .db
        .run(move |conn| {
            let target_list_id = match list_id {
                Some(lid) => lid,
                None => TasksService::get_lists(conn).map_err(map_db_err)?[0]
                    .id
                    .clone(),
            };
            let display_list_id = active_list_id.as_deref().unwrap_or(&target_list_id);

            match TasksService::create_task(
                conn,
                &target_list_id,
                &title,
                &notes,
                due_date.as_deref(),
                recurrence_freq.as_deref(),
                Some(&recurrence_interval),
                today,
            ) {
                Ok(_) => {
                    let ws = resolve_workspace_state(
                        conn,
                        Some(&view),
                        Some(display_list_id),
                        sort.as_deref(),
                    )
                    .map_err(map_db_err)?;
                    Ok((ws, String::new(), String::new(), StatusCode::OK, true))
                }
                Err(TasksError::Validation(msg) | TasksError::NotFound(msg)) => {
                    let ws = resolve_workspace_state(
                        conn,
                        Some(&view),
                        Some(display_list_id),
                        sort.as_deref(),
                    )
                    .map_err(map_db_err)?;
                    Ok((
                        ws,
                        msg,
                        "error".to_string(),
                        StatusCode::UNPROCESSABLE_ENTITY,
                        false,
                    ))
                }
                Err(err) => Err(map_db_err(err)),
            }
        })
        .await?;

    Ok(workspace_html_response(
        &ws,
        &alert_msg,
        &alert_kind,
        status,
        notify,
    ))
}

async fn get_item(
    State(state): State<AppState>,
    Path(task_id): Path<String>,
    Query(q): Query<ItemQuery>,
) -> Result<Response, AppError> {
    let view = if q.view.is_empty() {
        "list".to_string()
    } else {
        q.view
    };
    let sort = if q.sort.is_empty() {
        "manual".to_string()
    } else {
        q.sort
    };
    let list_id = q.list_id;

    let task = state
        .db
        .run(move |conn| TasksService::get_task(conn, &task_id).map_err(map_db_err))
        .await?;

    let Some(task) = task else {
        return Ok((StatusCode::NOT_FOUND, "Task not found").into_response());
    };

    let draggable = view != "all" && sort == "manual";
    let active_lid = if list_id.is_empty() {
        task.list_id.as_str()
    } else {
        list_id.as_str()
    };
    let frag = task_row(
        &task,
        &view,
        Some(active_lid),
        &sort,
        Some(local_today()),
        draggable,
    );
    Ok(Html(frag.into_string()).into_response())
}

async fn get_item_edit(
    State(state): State<AppState>,
    Path(task_id): Path<String>,
    Query(q): Query<ItemQuery>,
) -> Result<Response, AppError> {
    let view = if q.view.is_empty() {
        "list".to_string()
    } else {
        q.view
    };
    let sort = if q.sort.is_empty() {
        "manual".to_string()
    } else {
        q.sort
    };
    let list_id = q.list_id;

    let data = state
        .db
        .run(move |conn| {
            let task = TasksService::get_task(conn, &task_id).map_err(map_db_err)?;
            let lists = TasksService::get_lists(conn).map_err(map_db_err)?;
            Ok((task, lists))
        })
        .await?;

    let (Some(task), lists) = data else {
        return Ok((StatusCode::NOT_FOUND, "Task not found").into_response());
    };

    let active_lid = if list_id.is_empty() {
        task.list_id.as_str()
    } else {
        list_id.as_str()
    };
    let frag = task_row_edit(
        &task,
        &lists,
        &view,
        Some(active_lid),
        &sort,
        &TaskEditDraft::default(),
    );
    Ok(Html(frag.into_string()).into_response())
}

#[allow(clippy::large_enum_variant)]
enum PutItemOutcome {
    Saved {
        updated: TaskItem,
        ws: WorkspaceState,
    },
    Conflict {
        latest: TaskItem,
        current_version: i64,
        lists: Vec<TaskList>,
    },
    ValidationOnExisting {
        existing: TaskItem,
        lists: Vec<TaskList>,
        msg: String,
    },
    NotFound {
        ws: WorkspaceState,
        msg: String,
    },
}

async fn put_item(
    State(state): State<AppState>,
    Path(task_id): Path<String>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Response, AppError> {
    let json_mode = wants_json(&headers);
    let pairs = parse_form_pairs(&body);
    let view = form_get(&pairs, "view")
        .filter(|s| !s.is_empty())
        .unwrap_or("list")
        .to_string();
    let active_list_id = form_get(&pairs, "active_list_id")
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    let sort = form_get(&pairs, "sort")
        .filter(|s| !s.is_empty())
        .unwrap_or("manual")
        .to_string();
    let list_id = form_get(&pairs, "list_id")
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    let title = form_get(&pairs, "title").unwrap_or("").to_string();
    let notes = form_get(&pairs, "notes").unwrap_or("").to_string();
    let due_date = form_get(&pairs, "due_date")
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    let recurrence_freq = form_get(&pairs, "recurrence_freq")
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    let recurrence_interval = form_get(&pairs, "recurrence_interval")
        .unwrap_or("1")
        .to_string();
    let expected_version = parse_int(form_get(&pairs, "expected_version"));
    let force = parse_bool(form_get(&pairs, "force"));
    let today = local_today();

    let task_id_for_db = task_id.clone();
    let view_for_db = view.clone();
    let active_list_id_for_db = active_list_id.clone();
    let sort_for_db = sort.clone();
    let list_id_for_db = list_id.clone();
    let title_for_db = title.clone();
    let notes_for_db = notes.clone();
    let due_date_for_db = due_date.clone();
    let recurrence_freq_for_db = recurrence_freq.clone();
    let recurrence_interval_for_db = recurrence_interval.clone();

    let outcome = state
        .db
        .run(move |conn| {
            match TasksService::update_task(
                conn,
                &task_id_for_db,
                list_id_for_db.as_deref(),
                &title_for_db,
                &notes_for_db,
                due_date_for_db.as_deref(),
                recurrence_freq_for_db.as_deref(),
                Some(&recurrence_interval_for_db),
                expected_version,
                force,
                today,
            ) {
                Ok(updated) => {
                    let display_list_id =
                        active_list_id_for_db.as_deref().unwrap_or(&updated.list_id);
                    let ws = resolve_workspace_state(
                        conn,
                        Some(&view_for_db),
                        Some(display_list_id),
                        Some(&sort_for_db),
                    )
                    .map_err(map_db_err)?;
                    Ok(PutItemOutcome::Saved { updated, ws })
                }
                Err(TasksError::Conflict(info)) if info.current_task.is_some() => {
                    let lists = TasksService::get_lists(conn).map_err(map_db_err)?;
                    Ok(PutItemOutcome::Conflict {
                        latest: info.current_task.unwrap(),
                        current_version: info.current_version,
                        lists,
                    })
                }
                Err(TasksError::Validation(msg) | TasksError::NotFound(msg)) => {
                    if let Some(existing) =
                        TasksService::get_task(conn, &task_id_for_db).map_err(map_db_err)?
                    {
                        let lists = TasksService::get_lists(conn).map_err(map_db_err)?;
                        Ok(PutItemOutcome::ValidationOnExisting {
                            existing,
                            lists,
                            msg,
                        })
                    } else {
                        let ws = resolve_workspace_state(
                            conn,
                            Some(&view_for_db),
                            active_list_id_for_db.as_deref(),
                            Some(&sort_for_db),
                        )
                        .map_err(map_db_err)?;
                        Ok(PutItemOutcome::NotFound { ws, msg })
                    }
                }
                Err(err) => Err(map_db_err(err)),
            }
        })
        .await?;

    let retarget_val = HeaderValue::from_str(&format!("#task-row-{task_id}"))
        .unwrap_or_else(|_| HeaderValue::from_static("#tasks-workspace"));

    match outcome {
        PutItemOutcome::Saved { updated, ws } => {
            if json_mode {
                Ok(Json(json!({
                    "status": "saved",
                    "id": updated.id,
                    "version": updated.version,
                }))
                .into_response())
            } else {
                Ok(workspace_html_response(&ws, "", "", StatusCode::OK, true))
            }
        }
        PutItemOutcome::Conflict {
            latest,
            current_version,
            lists,
        } => {
            if json_mode {
                return Ok((
                    StatusCode::CONFLICT,
                    Json(json!({
                        "status": "conflict",
                        "current_version": current_version,
                        "current": {
                            "id": latest.id,
                            "title": latest.title,
                            "notes": latest.notes,
                            "due_date": latest.due_date,
                            "version": latest.version,
                        }
                    })),
                )
                    .into_response());
            }
            let draft = TaskEditDraft {
                error_message: "",
                conflict_server_task: Some(&latest),
                title: Some(&title),
                notes: Some(&notes),
                due_date: Some(due_date.as_deref().unwrap_or("")),
                recurrence_freq: Some(recurrence_freq.as_deref().unwrap_or("")),
                recurrence_interval: Some(parse_int(Some(&recurrence_interval)).unwrap_or(1)),
                list_id: Some(list_id.as_deref().unwrap_or(&latest.list_id)),
            };
            let frag = task_row_edit(
                &latest,
                &lists,
                &view,
                Some(active_list_id.as_deref().unwrap_or(&latest.list_id)),
                &sort,
                &draft,
            );
            let mut resp = (StatusCode::CONFLICT, Html(frag.into_string())).into_response();
            resp.headers_mut()
                .insert(HeaderName::from_static("hx-retarget"), retarget_val);
            resp.headers_mut().insert(
                HeaderName::from_static("hx-reswap"),
                HeaderValue::from_static("outerHTML"),
            );
            Ok(resp)
        }
        PutItemOutcome::ValidationOnExisting {
            existing,
            lists,
            msg,
        } => {
            let draft = TaskEditDraft {
                error_message: &msg,
                conflict_server_task: None,
                title: Some(&title),
                notes: Some(&notes),
                due_date: Some(due_date.as_deref().unwrap_or("")),
                recurrence_freq: Some(recurrence_freq.as_deref().unwrap_or("")),
                recurrence_interval: Some(parse_int(Some(&recurrence_interval)).unwrap_or(1)),
                list_id: Some(list_id.as_deref().unwrap_or(&existing.list_id)),
            };
            let frag = task_row_edit(
                &existing,
                &lists,
                &view,
                Some(active_list_id.as_deref().unwrap_or(&existing.list_id)),
                &sort,
                &draft,
            );
            let mut resp =
                (StatusCode::UNPROCESSABLE_ENTITY, Html(frag.into_string())).into_response();
            resp.headers_mut()
                .insert(HeaderName::from_static("hx-retarget"), retarget_val);
            resp.headers_mut().insert(
                HeaderName::from_static("hx-reswap"),
                HeaderValue::from_static("outerHTML"),
            );
            Ok(resp)
        }
        PutItemOutcome::NotFound { ws, msg } => Ok(workspace_html_response(
            &ws,
            &msg,
            "error",
            StatusCode::NOT_FOUND,
            false,
        )),
    }
}

#[allow(clippy::large_enum_variant)]
enum ToggleOutcome {
    Ok {
        updated: TaskItem,
        spawned: Option<TaskItem>,
        ws: WorkspaceState,
    },
    Conflict {
        current_version: i64,
        ws: WorkspaceState,
    },
    NotFound {
        ws: WorkspaceState,
    },
}

async fn post_toggle_item(
    State(state): State<AppState>,
    Path(task_id): Path<String>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Response, AppError> {
    let json_mode = wants_json(&headers);
    let pairs = parse_form_pairs(&body);
    let view = form_get(&pairs, "view")
        .filter(|s| !s.is_empty())
        .unwrap_or("list")
        .to_string();
    let active_list_id = form_get(&pairs, "list_id")
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    let sort = form_get(&pairs, "sort")
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    let expected_version = parse_int(form_get(&pairs, "expected_version"));
    let force = parse_bool(form_get(&pairs, "force"));
    let today = local_today();

    let outcome = state
        .db
        .run(move |conn| {
            match TasksService::toggle_task(conn, &task_id, expected_version, force, today) {
                Ok((updated, spawned)) => {
                    let display_list_id = active_list_id.as_deref().unwrap_or(&updated.list_id);
                    let ws = resolve_workspace_state(
                        conn,
                        Some(&view),
                        Some(display_list_id),
                        sort.as_deref(),
                    )
                    .map_err(map_db_err)?;
                    Ok(ToggleOutcome::Ok {
                        updated,
                        spawned,
                        ws,
                    })
                }
                Err(TasksError::Conflict(info)) => {
                    let ws = resolve_workspace_state(
                        conn,
                        Some(&view),
                        active_list_id.as_deref(),
                        sort.as_deref(),
                    )
                    .map_err(map_db_err)?;
                    Ok(ToggleOutcome::Conflict {
                        current_version: info.current_version,
                        ws,
                    })
                }
                Err(TasksError::NotFound(_)) => {
                    let ws = resolve_workspace_state(
                        conn,
                        Some(&view),
                        active_list_id.as_deref(),
                        sort.as_deref(),
                    )
                    .map_err(map_db_err)?;
                    Ok(ToggleOutcome::NotFound { ws })
                }
                Err(err) => Err(map_db_err(err)),
            }
        })
        .await?;

    match outcome {
        ToggleOutcome::Ok {
            updated,
            spawned,
            ws,
        } => {
            if json_mode {
                Ok(Json(json!({
                    "status": "ok",
                    "completed": updated.completed,
                    "version": updated.version,
                    "spawned_id": spawned.as_ref().map(|s| s.id.as_str()),
                    "spawned_due_date": spawned.as_ref().and_then(|s| s.due_date.as_deref()),
                }))
                .into_response())
            } else {
                Ok(workspace_html_response(&ws, "", "", StatusCode::OK, true))
            }
        }
        ToggleOutcome::Conflict {
            current_version,
            ws,
        } => {
            if json_mode {
                Ok((
                    StatusCode::CONFLICT,
                    Json(json!({
                        "status": "conflict",
                        "current_version": current_version,
                    })),
                )
                    .into_response())
            } else {
                Ok(workspace_html_response(
                    &ws,
                    "That task changed in another tab. Refreshed with the latest state.",
                    "conflict",
                    StatusCode::CONFLICT,
                    false,
                ))
            }
        }
        ToggleOutcome::NotFound { ws } => Ok(workspace_html_response(
            &ws,
            "That task was already deleted in another tab.",
            "conflict",
            StatusCode::CONFLICT,
            false,
        )),
    }
}

async fn delete_item(
    State(state): State<AppState>,
    Path(task_id): Path<String>,
    Query(query): Query<HashMap<String, String>>,
    body: Bytes,
) -> Result<Response, AppError> {
    let pairs = parse_form_pairs(&body);
    let view = form_get(&pairs, "view")
        .or_else(|| query.get("view").map(String::as_str))
        .filter(|s| !s.is_empty())
        .unwrap_or("list")
        .to_string();
    let active_list_id = form_get(&pairs, "list_id")
        .or_else(|| query.get("list_id").map(String::as_str))
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    let sort = form_get(&pairs, "sort")
        .or_else(|| query.get("sort").map(String::as_str))
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    let expected_version = parse_int(
        form_get(&pairs, "expected_version")
            .or_else(|| query.get("expected_version").map(String::as_str)),
    );
    let force =
        parse_bool(form_get(&pairs, "force").or_else(|| query.get("force").map(String::as_str)));

    let (ws, alert_msg, alert_kind, status, notify) = state
        .db
        .run(move |conn| {
            match TasksService::delete_task(conn, &task_id, expected_version, force) {
                Ok(_) | Err(TasksError::NotFound(_)) => {
                    let ws = resolve_workspace_state(
                        conn,
                        Some(&view),
                        active_list_id.as_deref(),
                        sort.as_deref(),
                    )
                    .map_err(map_db_err)?;
                    Ok((ws, String::new(), String::new(), StatusCode::OK, true))
                }
                Err(TasksError::Conflict(_)) => {
                    let ws = resolve_workspace_state(
                        conn,
                        Some(&view),
                        active_list_id.as_deref(),
                        sort.as_deref(),
                    )
                    .map_err(map_db_err)?;
                    Ok((
                        ws,
                        "That task was updated in another tab before deleting. Refreshed latest state."
                            .to_string(),
                        "conflict".to_string(),
                        StatusCode::CONFLICT,
                        false,
                    ))
                }
                Err(err) => Err(map_db_err(err)),
            }
        })
        .await?;

    Ok(workspace_html_response(
        &ws,
        &alert_msg,
        &alert_kind,
        status,
        notify,
    ))
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/scratchpad", get(legacy_scratchpad_redirect))
        .route("/tasks", get(get_tasks_page))
        .route("/tasks/workspace", get(get_tasks_workspace))
        .route("/tasks/sync-state", get(get_sync_state))
        .route(
            "/tasks/scratchpad",
            get(get_scratchpad)
                .put(put_scratchpad)
                .post(post_scratchpad),
        )
        .route("/tasks/lists", post(post_list))
        .route("/tasks/lists/{list_id}", put(put_list).delete(delete_list))
        .route("/tasks/lists/{list_id}/reorder", post(post_reorder))
        .route("/tasks/lists/{list_id}/completed", delete(delete_completed))
        .route("/tasks/items", post(post_item))
        .route(
            "/tasks/items/{task_id}",
            get(get_item).put(put_item).delete(delete_item),
        )
        .route("/tasks/items/{task_id}/edit", get(get_item_edit))
        .route("/tasks/items/{task_id}/toggle", post(post_toggle_item))
}
