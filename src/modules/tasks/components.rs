use jiff::civil::Date;
use maud::{html, Markup};
use serde_json::json;

use crate::modules::tasks::models::{ScratchpadNote, TaskItem, TaskList};
use crate::modules::tasks::recurrence::format_recurrence;
use crate::platform::dates::{fmt_date_with_context, local_today, parse_iso_date};

fn encode_query(pairs: &[(&str, &str)]) -> String {
    serde_urlencoded::to_string(pairs).unwrap_or_default()
}

pub fn workspace_url(view: &str, list_id: Option<&str>, sort: Option<&str>) -> String {
    let mut params: Vec<(&str, &str)> = Vec::new();
    if view == "all" {
        params.push(("view", "all"));
    } else if let Some(lid) = list_id.filter(|s| !s.is_empty()) {
        params.push(("list", lid));
    }
    if let Some(s) = sort.filter(|s| !s.is_empty()) {
        params.push(("sort", s));
    }
    let qs = encode_query(&params);
    if qs.is_empty() {
        "/tasks/workspace".to_string()
    } else {
        format!("/tasks/workspace?{qs}")
    }
}

pub fn page_url(view: &str, list_id: Option<&str>, sort: Option<&str>) -> String {
    let mut params: Vec<(&str, &str)> = Vec::new();
    if view == "all" {
        params.push(("view", "all"));
    } else if let Some(lid) = list_id.filter(|s| !s.is_empty()) {
        params.push(("list", lid));
    }
    if let Some(s) = sort.filter(|s| !s.is_empty()) {
        params.push(("sort", s));
    }
    let qs = encode_query(&params);
    if qs.is_empty() {
        "/tasks".to_string()
    } else {
        format!("/tasks?{qs}")
    }
}

fn due_badge(due_date: Option<&str>, today: Date, completed: bool) -> Option<Markup> {
    let due = due_date.filter(|s| !s.is_empty())?;
    let label = fmt_date_with_context(due, Some(today));
    let cls = if completed {
        "badge badge-ghost badge-xs text-[11px] cc-muted"
    } else {
        let parsed = parse_iso_date(due).unwrap_or(today);
        if parsed < today {
            "badge badge-error badge-outline badge-xs text-[11px]"
        } else if parsed == today {
            "badge badge-primary badge-outline badge-xs text-[11px]"
        } else {
            "badge badge-ghost badge-xs text-[11px] cc-muted"
        }
    };
    Some(html! {
        span class=(cls) data-testid="task-due-badge" { (label) }
    })
}

fn recurrence_badge(freq: Option<&str>, interval: i64) -> Option<Markup> {
    let label = format_recurrence(freq, interval);
    if label.is_empty() {
        return None;
    }
    Some(html! {
        span class="badge badge-ghost badge-xs text-[11px] cc-muted" data-testid="task-recurrence-badge" {
            "↻ " (label)
        }
    })
}

fn conflict_banner(message: &str, reload_url: &str) -> Markup {
    html! {
        div
            role="alert"
            data-testid="tasks-conflict-banner"
            class="alert alert-warning alert-soft text-sm py-2.5 px-3.5 rounded-xl"
        {
            div class="flex flex-wrap items-center justify-between gap-2 w-full" {
                span class="text-sm font-medium" { (message) }
                button
                    type="button"
                    hx-get=(reload_url)
                    hx-target="#tasks-workspace"
                    hx-swap="outerHTML"
                    data-testid="tasks-conflict-reload"
                    class="btn btn-xs btn-warning"
                {
                    "Reload latest"
                }
            }
        }
    }
}

fn error_banner(message: &str) -> Markup {
    html! {
        div
            role="alert"
            data-testid="tasks-error-banner"
            class="alert alert-error alert-soft text-sm py-2.5 px-3.5 rounded-xl"
        {
            span class="text-sm" { (message) }
        }
    }
}

pub fn task_row(
    task: &TaskItem,
    view: &str,
    active_list_id: Option<&str>,
    sort: &str,
    today: Option<Date>,
    draggable: bool,
) -> Markup {
    let ref_today = today.unwrap_or_else(local_today);
    let show_list_badge = view == "all";

    let due_el = due_badge(task.due_date.as_deref(), ref_today, task.completed);
    let rec_el = recurrence_badge(task.recurrence_freq.as_deref(), task.recurrence_interval);
    let has_meta =
        due_el.is_some() || rec_el.is_some() || (show_list_badge && !task.list_name.is_empty());

    let vals_json = json!({
        "expected_version": task.version.to_string(),
        "view": view,
        "list_id": active_list_id.unwrap_or(""),
        "sort": sort,
    })
    .to_string();

    let edit_qs = encode_query(&[
        ("view", view),
        ("list_id", active_list_id.unwrap_or("")),
        ("sort", sort),
    ]);

    let check_cls = if task.completed {
        "tasks-check-btn tasks-check-done"
    } else {
        "tasks-check-btn"
    };
    let check_icon = if task.completed { "✓" } else { "" };
    let toggle_label = if task.completed {
        "Mark incomplete"
    } else {
        "Mark complete"
    };
    let title_cls = if task.completed {
        "text-sm font-medium line-through cc-muted break-words"
    } else {
        "text-sm font-medium text-base-content break-words"
    };
    let is_draggable = draggable && !task.completed;
    let row_id = format!("task-row-{}", task.id);
    let row_target = format!("#{row_id}");

    html! {
        li
            id=(row_id)
            data-testid="task-row"
            data-task-id=(task.id)
            data-task-version=(task.version)
            data-completed=(if task.completed { "true" } else { "false" })
            draggable=[is_draggable.then_some("true")]
            data-draggable-task=[is_draggable.then_some("true")]
            class="tasks-item-row group flex items-start gap-2.5 rounded-xl px-3 py-2.5 transition-colors hover:bg-base-200/50"
        {
            @if is_draggable {
                span
                    title="Drag to reorder"
                    aria-label="Drag to reorder"
                    data-testid="task-drag-handle"
                    class="tasks-drag-handle cursor-grab text-xs cc-subtle select-none px-1 py-1 rounded hover:text-base-content"
                {
                    "⋮⋮"
                }
            }
            button
                type="button"
                aria-label=(toggle_label)
                title=(toggle_label)
                hx-post=(format!("/tasks/items/{}/toggle", task.id))
                hx-vals=(vals_json)
                hx-target="#tasks-workspace"
                hx-swap="outerHTML"
                data-testid="task-toggle"
                class=(check_cls)
            {
                (check_icon)
            }
            div
                hx-get=(format!("/tasks/items/{}/edit?{edit_qs}", task.id))
                hx-target=(row_target)
                hx-swap="outerHTML"
                role="button"
                tabindex="0"
                data-testid="task-body"
                class="flex-1 min-w-0 cursor-pointer"
            {
                div class=(title_cls) data-testid="task-title" { (task.title) }
                @if !task.notes.is_empty() {
                    p class="text-xs cc-muted whitespace-pre-line line-clamp-2 mt-0.5" data-testid="task-notes-preview" {
                        (task.notes)
                    }
                }
                @if has_meta {
                    div class="flex flex-wrap items-center gap-1.5 mt-1.5" {
                        @if let Some(el) = due_el { (el) }
                        @if let Some(el) = rec_el { (el) }
                        @if show_list_badge && !task.list_name.is_empty() {
                            span class="badge badge-neutral badge-xs text-[11px]" data-testid="task-list-badge" {
                                (task.list_name)
                            }
                        }
                    }
                }
            }
            button
                type="button"
                aria-label="Delete task"
                title="Delete task"
                hx-delete=(format!("/tasks/items/{}", task.id))
                hx-vals=(vals_json)
                hx-target="#tasks-workspace"
                hx-swap="outerHTML"
                data-testid="task-delete"
                class="btn btn-ghost btn-xs opacity-60 sm:opacity-0 sm:group-hover:opacity-100 focus:opacity-100 text-base-content/60 hover:text-error shrink-0"
            {
                "✕"
            }
        }
    }
}

#[derive(Default)]
pub struct TaskEditDraft<'a> {
    pub error_message: &'a str,
    pub conflict_server_task: Option<&'a TaskItem>,
    pub title: Option<&'a str>,
    pub notes: Option<&'a str>,
    pub due_date: Option<&'a str>,
    pub recurrence_freq: Option<&'a str>,
    pub recurrence_interval: Option<i64>,
    pub list_id: Option<&'a str>,
}

pub fn task_row_edit(
    task: &TaskItem,
    lists: &[TaskList],
    view: &str,
    active_list_id: Option<&str>,
    sort: &str,
    draft: &TaskEditDraft<'_>,
) -> Markup {
    let cur_title = draft.title.unwrap_or(&task.title);
    let cur_notes = draft.notes.unwrap_or(&task.notes);
    let cur_due = draft
        .due_date
        .unwrap_or(task.due_date.as_deref().unwrap_or(""));
    let cur_freq = draft
        .recurrence_freq
        .unwrap_or(task.recurrence_freq.as_deref().unwrap_or(""));
    let cur_interval = draft
        .recurrence_interval
        .unwrap_or(task.recurrence_interval.max(1));
    let cur_list_id = draft.list_id.unwrap_or(&task.list_id);

    let cancel_qs = encode_query(&[
        ("view", view),
        ("list_id", active_list_id.unwrap_or("")),
        ("sort", sort),
    ]);

    let row_id = format!("task-row-{}", task.id);
    let row_target = format!("#{row_id}");

    let delete_vals = json!({
        "expected_version": task.version.to_string(),
        "view": view,
        "list_id": active_list_id.unwrap_or(""),
        "sort": sort,
    })
    .to_string();

    let freq_options = [
        ("", "Does not repeat"),
        ("daily", "Daily"),
        ("weekly", "Weekly"),
        ("monthly", "Monthly"),
        ("yearly", "Yearly"),
    ];

    html! {
        li
            id=(row_id)
            data-testid="task-row-editing"
            data-task-id=(task.id)
            data-task-version=(task.version)
            class="rounded-xl border border-primary/40 bg-base-200/40 p-3.5"
        {
            form
                hx-put=(format!("/tasks/items/{}", task.id))
                hx-target="#tasks-workspace"
                hx-swap="outerHTML"
                data-testid="task-edit-form"
                data-inline-task-editor="true"
                class="flex flex-col gap-2.5 w-full"
            {
                @if let Some(server_task) = draft.conflict_server_task {
                    @let server_summary = {
                        let mut meta = Vec::new();
                        if let Some(d) = server_task.due_date.as_deref().filter(|s| !s.is_empty()) {
                            meta.push(format!("Due: {d}"));
                        }
                        let rec_lbl = format_recurrence(
                            server_task.recurrence_freq.as_deref(),
                            server_task.recurrence_interval,
                        );
                        if !rec_lbl.is_empty() {
                            meta.push(format!("Repeat: {rec_lbl}"));
                        }
                        let mut summary = format!(
                            "Latest version (v{}): \"{}\"",
                            server_task.version, server_task.title
                        );
                        if !meta.is_empty() {
                            summary.push_str(&format!(" ({})", meta.join(", ")));
                        }
                        summary
                    };
                    div
                        role="alert"
                        data-testid="task-edit-conflict"
                        class="flex flex-col sm:flex-row sm:items-center justify-between gap-2 rounded-lg border border-warning/40 bg-warning/10 p-2.5"
                    {
                        div class="flex-1 min-w-0" {
                            p class="text-xs font-semibold text-warning" {
                                "This task was updated in another tab."
                            }
                            p class="text-xs cc-muted mt-0.5" { (server_summary) }
                            @if !server_task.notes.is_empty() {
                                p class="text-xs cc-muted mt-0.5 whitespace-pre-line" {
                                    "Notes: " (server_task.notes)
                                }
                            }
                        }
                        div class="flex items-center gap-2 shrink-0" {
                            button
                                type="button"
                                hx-get=(format!("/tasks/items/{}/edit?{cancel_qs}", task.id))
                                hx-target=(row_target)
                                hx-swap="outerHTML"
                                data-testid="task-conflict-reload"
                                class="btn btn-xs btn-warning"
                            {
                                "Reload latest"
                            }
                            button
                                type="submit"
                                name="force"
                                value="true"
                                data-testid="task-conflict-force"
                                class="btn btn-xs btn-outline btn-warning"
                            {
                                "Force save"
                            }
                        }
                    }
                }
                @if !draft.error_message.is_empty() {
                    (error_banner(draft.error_message))
                }
                input type="hidden" name="expected_version" value=(task.version);
                input type="hidden" name="view" value=(view);
                input type="hidden" name="active_list_id" value=(active_list_id.unwrap_or(""));
                input type="hidden" name="sort" value=(sort);
                div class="flex flex-col gap-2" {
                    input
                        type="text"
                        name="title"
                        value=(cur_title)
                        placeholder="Task title"
                        required
                        autofocus
                        data-testid="task-edit-title"
                        class="input input-sm input-bordered w-full font-medium";
                    textarea
                        name="notes"
                        placeholder="Add details or notes…"
                        rows="2"
                        data-testid="task-edit-notes"
                        class="textarea textarea-sm textarea-bordered w-full text-sm leading-relaxed"
                    {
                        (cur_notes)
                    }
                }
                div class="grid grid-cols-2 sm:grid-cols-4 gap-2" {
                    div class="flex flex-col gap-1" {
                        label class="text-[11px] cc-muted" { "Due date" }
                        input
                            type="date"
                            name="due_date"
                            value=(cur_due)
                            data-testid="task-edit-due-date"
                            class="input input-xs input-bordered w-full";
                    }
                    div class="flex flex-col gap-1" {
                        label class="text-[11px] cc-muted" { "Repeat" }
                        select
                            name="recurrence_freq"
                            data-testid="task-edit-recurrence-freq"
                            class="select select-xs select-bordered w-full"
                        {
                            @for (val, lbl) in freq_options {
                                option value=(val) selected[val == cur_freq] { (lbl) }
                            }
                        }
                    }
                    div class="flex flex-col gap-1" {
                        label class="text-[11px] cc-muted" { "Every" }
                        input
                            type="number"
                            name="recurrence_interval"
                            value=(cur_interval)
                            min="1"
                            max="365"
                            data-testid="task-edit-recurrence-interval"
                            class="input input-xs input-bordered w-full";
                    }
                    div class="flex flex-col gap-1" {
                        label class="text-[11px] cc-muted" { "List" }
                        select
                            name="list_id"
                            data-testid="task-edit-list"
                            class="select select-xs select-bordered w-full"
                        {
                            @for lst in lists {
                                option value=(lst.id) selected[lst.id == cur_list_id] { (lst.name) }
                            }
                        }
                    }
                }
                div class="flex items-center justify-between pt-1" {
                    div class="flex items-center gap-2" {
                        button
                            type="submit"
                            data-testid="task-edit-save"
                            class="btn btn-primary btn-xs"
                        {
                            "Save"
                        }
                        button
                            type="button"
                            hx-get=(format!("/tasks/items/{}?{cancel_qs}", task.id))
                            hx-target=(row_target)
                            hx-swap="outerHTML"
                            data-testid="task-edit-cancel"
                            class="btn btn-ghost btn-xs"
                        {
                            "Cancel"
                        }
                    }
                    button
                        type="button"
                        hx-delete=(format!("/tasks/items/{}", task.id))
                        hx-vals=(delete_vals)
                        hx-target="#tasks-workspace"
                        hx-swap="outerHTML"
                        data-testid="task-edit-delete"
                        class="btn btn-ghost btn-xs text-error"
                    {
                        "Delete"
                    }
                }
            }
        }
    }
}

pub fn tasks_sidebar(lists: &[TaskList], view: &str, active_list_id: Option<&str>) -> Markup {
    let total_incomplete: i64 = lists.iter().map(|l| l.incomplete_count).sum();
    let all_active = view == "all";
    let all_cls = if all_active {
        "flex items-center justify-between gap-2 w-full rounded-xl px-3 py-2 text-sm font-semibold bg-primary/15 text-primary"
    } else {
        "flex items-center justify-between gap-2 w-full rounded-xl px-3 py-2 text-sm text-base-content/80 hover:bg-base-200/70"
    };

    html! {
        aside id="tasks-sidebar" data-testid="tasks-sidebar" class="tasks-sidebar" {
            div class="cc-glass rounded-2xl p-3.5 flex flex-col" {
                div class="flex flex-col" {
                    span class="text-[11px] font-semibold uppercase tracking-wider cc-subtle px-2" { "Views" }
                    ul class="flex flex-col gap-1 mt-1" {
                        li {
                            a
                                href=(page_url("all", None, None))
                                hx-get=(workspace_url("all", None, None))
                                hx-target="#tasks-workspace"
                                hx-swap="outerHTML"
                                hx-push-url=(page_url("all", None, None))
                                data-testid="nav-view-all"
                                class=(all_cls)
                            {
                                span class="truncate" { "All Tasks" }
                                span class="badge badge-xs badge-ghost cc-muted" data-testid="all-tasks-count" {
                                    (total_incomplete)
                                }
                            }
                        }
                    }
                }
                div class="border-t border-base-300/60 my-3" {}
                div class="flex flex-col" {
                    span class="text-[11px] font-semibold uppercase tracking-wider cc-subtle px-2" { "Lists" }
                    ul class="flex flex-col gap-1 mt-1" data-testid="lists-nav" {
                        @for lst in lists {
                            @let is_active = view != "all" && active_list_id == Some(lst.id.as_str());
                            @let cls = if is_active {
                                "flex items-center justify-between gap-2 w-full rounded-xl px-3 py-2 text-sm font-semibold bg-primary/15 text-primary"
                            } else {
                                "flex items-center justify-between gap-2 w-full rounded-xl px-3 py-2 text-sm text-base-content/80 hover:bg-base-200/70"
                            };
                            li {
                                a
                                    href=(page_url("list", Some(&lst.id), None))
                                    hx-get=(workspace_url("list", Some(&lst.id), None))
                                    hx-target="#tasks-workspace"
                                    hx-swap="outerHTML"
                                    hx-push-url=(page_url("list", Some(&lst.id), None))
                                    data-testid=(format!("list-nav-{}", lst.id))
                                    data-list-id=(lst.id)
                                    data-list-name=(lst.name)
                                    class=(cls)
                                {
                                    span class="truncate" { (lst.name) }
                                    span class="badge badge-xs badge-ghost cc-muted" data-testid=(format!("list-count-{}", lst.id)) {
                                        (lst.incomplete_count)
                                    }
                                }
                            }
                        }
                    }
                }
                form
                    hx-post="/tasks/lists"
                    hx-target="#tasks-workspace"
                    hx-swap="outerHTML"
                    data-testid="create-list-form"
                    class="flex items-center gap-1.5 mt-3 pt-3 border-t border-base-300/60"
                {
                    input
                        type="text"
                        name="name"
                        placeholder="New list…"
                        required
                        maxlength="100"
                        data-testid="new-list-name"
                        class="input input-xs input-bordered flex-1 min-w-0";
                    button
                        type="submit"
                        aria-label="Create list"
                        title="Create list"
                        data-testid="create-list-submit"
                        class="btn btn-xs btn-primary shrink-0"
                    {
                        "+"
                    }
                }
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub fn tasks_workspace(
    lists: &[TaskList],
    view: &str,
    active_list: Option<&TaskList>,
    incomplete_tasks: &[TaskItem],
    completed_tasks: &[TaskItem],
    sort: &str,
    sync_fingerprint: &str,
    alert_message: &str,
    alert_kind: &str,
    today: Option<Date>,
) -> Markup {
    let ref_today = today.unwrap_or_else(local_today);
    let active_list_id = active_list
        .map(|l| l.id.as_str())
        .or_else(|| lists.first().map(|l| l.id.as_str()))
        .unwrap_or("");
    let is_all = view == "all";
    let can_drag = !is_all && sort == "manual" && active_list.is_some();

    let ws_url = workspace_url(
        view,
        if is_all { None } else { Some(active_list_id) },
        Some(sort),
    );
    let alert_el = if !alert_message.is_empty() {
        if alert_kind == "conflict" {
            Some(conflict_banner(alert_message, &ws_url))
        } else {
            Some(error_banner(alert_message))
        }
    } else {
        None
    };

    let header_section = if is_all {
        let sort_options = [
            ("due_date", "Sort: Date"),
            ("title", "Sort: Title"),
            ("list", "Sort: List"),
        ];
        html! {
            div class="flex flex-wrap items-center justify-between gap-3" {
                div class="flex items-baseline gap-2.5" {
                    h2 class="text-xl font-semibold text-base-content" data-testid="active-list-title" {
                        "All Tasks"
                    }
                    span class="text-xs cc-muted" { (incomplete_tasks.len()) " remaining" }
                }
                select
                    name="sort"
                    hx-get="/tasks/workspace?view=all"
                    hx-target="#tasks-workspace"
                    hx-swap="outerHTML"
                    hx-include="this"
                    data-testid="all-sort-select"
                    class="select select-xs select-bordered w-36"
                {
                    @for (val, lbl) in sort_options {
                        option value=(val) selected[val == sort] { (lbl) }
                    }
                }
            }
        }
    } else {
        let lst = active_list.expect("active_list required when view != all");
        let sort_options = [
            ("manual", "Sort: My order"),
            ("due_date", "Sort: Date"),
            ("title", "Sort: Title"),
        ];
        let can_delete_list = lists.len() > 1;
        let expected_ver_vals = json!({ "expected_version": lst.version.to_string() }).to_string();
        html! {
            div class="flex flex-wrap items-center justify-between gap-3" {
                div class="flex flex-wrap items-center gap-2 min-w-0" {
                    div class="flex items-baseline gap-2.5 min-w-0" {
                        h2 class="text-xl font-semibold text-base-content truncate" data-testid="active-list-title" {
                            (lst.name)
                        }
                        span class="text-xs cc-muted shrink-0" { (incomplete_tasks.len()) " remaining" }
                    }
                    details class="dropdown" {
                        summary data-testid="rename-list-toggle" class="btn btn-ghost btn-xs list-none" {
                            "Rename"
                        }
                        form
                            hx-put=(format!("/tasks/lists/{}", lst.id))
                            hx-target="#tasks-workspace"
                            hx-swap="outerHTML"
                            data-testid="rename-list-form"
                            class="dropdown-content menu bg-base-100 border border-base-300/80 rounded-xl z-30 mt-1 p-2 shadow-xl flex flex-row items-center gap-1.5"
                        {
                            input type="hidden" name="expected_version" value=(lst.version);
                            input
                                type="text"
                                name="name"
                                value=(lst.name)
                                required
                                maxlength="100"
                                data-testid="rename-list-input"
                                class="input input-xs input-bordered w-44";
                            button
                                type="submit"
                                data-testid="rename-list-submit"
                                class="btn btn-xs btn-primary"
                            {
                                "Save"
                            }
                        }
                    }
                }
                div class="flex items-center gap-2 shrink-0" {
                    select
                        name="sort_mode"
                        hx-put=(format!("/tasks/lists/{}", lst.id))
                        hx-vals=(expected_ver_vals)
                        hx-target="#tasks-workspace"
                        hx-swap="outerHTML"
                        data-testid="list-sort-select"
                        class="select select-xs select-bordered w-36"
                    {
                        @for (val, lbl) in sort_options {
                            option value=(val) selected[val == sort] { (lbl) }
                        }
                    }
                    @if can_delete_list {
                        button
                            type="button"
                            hx-delete=(format!("/tasks/lists/{}", lst.id))
                            hx-vals=(expected_ver_vals)
                            hx-confirm=(format!("Delete list \"{}\" and all its tasks?", lst.name))
                            hx-target="#tasks-workspace"
                            hx-swap="outerHTML"
                            data-testid="delete-list-btn"
                            class="btn btn-ghost btn-xs text-error"
                        {
                            "Delete list"
                        }
                    }
                }
            }
        }
    };

    let quick_add_freq_options = [
        ("", "No repeat"),
        ("daily", "Daily"),
        ("weekly", "Weekly"),
        ("monthly", "Monthly"),
        ("yearly", "Yearly"),
    ];

    let quick_add_form = html! {
        form
            hx-post="/tasks/items"
            hx-target="#tasks-workspace"
            hx-swap="outerHTML"
            data-testid="quick-add-form"
            class="rounded-xl border border-base-300/70 bg-base-200/30 p-3"
        {
            input type="hidden" name="view" value=(view);
            input type="hidden" name="active_list_id" value=(active_list_id);
            input type="hidden" name="sort" value=(sort);
            @if !is_all {
                input type="hidden" name="list_id" value=(active_list_id);
            }
            div class="flex flex-wrap sm:flex-nowrap items-center gap-2" {
                input
                    type="text"
                    name="title"
                    placeholder="Add a task…"
                    required
                    maxlength="300"
                    data-testid="quick-add-title"
                    class="input input-sm input-bordered flex-1 min-w-0";
                @if is_all {
                    select
                        name="list_id"
                        aria-label="Target list"
                        data-testid="quick-add-list"
                        class="select select-sm select-bordered w-36 shrink-0"
                    {
                        @for lst in lists {
                            option value=(lst.id) selected[lst.id == active_list_id] { (lst.name) }
                        }
                    }
                }
                button
                    type="submit"
                    data-testid="quick-add-submit"
                    class="btn btn-primary btn-sm shrink-0"
                {
                    "Add"
                }
            }
            details class="mt-1" {
                summary
                    data-testid="quick-add-details-toggle"
                    class="text-xs cc-muted hover:text-base-content cursor-pointer select-none pt-1 list-none"
                {
                    "+ Details (due date, repeat, notes)"
                }
                div class="grid grid-cols-1 sm:grid-cols-3 gap-2 pt-2" {
                    div class="flex flex-col gap-1" {
                        label class="text-[11px] cc-muted" { "Due date" }
                        input
                            type="date"
                            name="due_date"
                            data-testid="quick-add-due-date"
                            class="input input-xs input-bordered w-full";
                    }
                    div class="flex flex-col gap-1" {
                        label class="text-[11px] cc-muted" { "Repeat" }
                        select
                            name="recurrence_freq"
                            data-testid="quick-add-recurrence-freq"
                            class="select select-xs select-bordered w-full"
                        {
                            @for (val, lbl) in quick_add_freq_options {
                                option value=(val) { (lbl) }
                            }
                        }
                    }
                    div class="flex flex-col gap-1" {
                        label class="text-[11px] cc-muted" { "Every" }
                        input
                            type="number"
                            name="recurrence_interval"
                            value="1"
                            min="1"
                            max="365"
                            data-testid="quick-add-recurrence-interval"
                            class="input input-xs input-bordered w-full";
                    }
                }
                textarea
                    name="notes"
                    placeholder="Notes (optional)…"
                    rows="2"
                    data-testid="quick-add-notes"
                    class="textarea textarea-xs textarea-bordered w-full mt-2"
                {}
            }
        }
    };

    let reorder_url = if can_drag {
        active_list
            .map(|l| format!("/tasks/lists/{}/reorder", l.id))
            .unwrap_or_default()
    } else {
        String::new()
    };
    let list_version = active_list
        .map(|l| l.version.to_string())
        .unwrap_or_default();

    let incomplete_el = if !incomplete_tasks.is_empty() {
        html! {
            ul
                id="tasks-incomplete-list"
                data-testid="tasks-incomplete-list"
                data-reorder-url=(reorder_url)
                data-list-version=(list_version)
                class="flex flex-col gap-1"
            {
                @for t in incomplete_tasks {
                    (task_row(t, view, Some(active_list_id), sort, Some(ref_today), can_drag))
                }
            }
        }
    } else {
        html! {
            div
                id="tasks-incomplete-list"
                data-testid="tasks-incomplete-list"
                class="rounded-xl border border-dashed border-base-300/60"
            {
                p class="text-sm cc-muted text-center py-8" {
                    "No tasks yet. Add one above to get started."
                }
            }
        }
    };

    html! {
        div
            id="tasks-workspace"
            data-testid="tasks-workspace"
            data-view=(view)
            data-active-list-id=(if is_all { "" } else { active_list_id })
            data-sort=(sort)
            data-sync-fingerprint=(sync_fingerprint)
            data-workspace-url=(ws_url)
            class="tasks-workspace"
        {
            (tasks_sidebar(lists, view, if is_all { None } else { Some(active_list_id) }))
            section id="tasks-main" data-testid="tasks-main" class="tasks-main min-w-0" {
                div class="cc-glass rounded-2xl p-4 sm:p-5 flex flex-col gap-4" {
                    div id="tasks-alert-slot" data-testid="tasks-alert-slot" class="empty:hidden" {
                        @if let Some(el) = alert_el { (el) }
                    }
                    (header_section)
                    (quick_add_form)
                    (incomplete_el)
                    @if !is_all {
                        @if let Some(lst) = active_list {
                            @if !completed_tasks.is_empty() {
                                details
                                    data-testid="completed-section"
                                    class="border-t border-base-300/60 pt-2 mt-2"
                                {
                                    summary class="cursor-pointer select-none py-2 list-none" {
                                        div class="flex items-center justify-between gap-2 w-full" {
                                            span
                                                data-testid="completed-count-label"
                                                class="text-xs font-semibold uppercase tracking-wider cc-muted"
                                            {
                                                "Completed (" (completed_tasks.len()) ")"
                                            }
                                            button
                                                type="button"
                                                hx-delete=(format!("/tasks/lists/{}/completed", lst.id))
                                                hx-target="#tasks-workspace"
                                                hx-swap="outerHTML"
                                                data-testid="delete-all-completed"
                                                class="btn btn-ghost btn-xs text-error"
                                            {
                                                "Delete all completed"
                                            }
                                        }
                                    }
                                    ul data-testid="tasks-completed-list" class="flex flex-col gap-1 pt-1" {
                                        @for t in completed_tasks {
                                            (task_row(t, view, Some(&lst.id), sort, Some(ref_today), false))
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

pub fn scratchpad_drawer(note: &ScratchpadNote, open_initially: bool) -> Markup {
    let drawer_cls = if open_initially {
        "tasks-scratchpad-drawer"
    } else {
        "tasks-scratchpad-drawer hidden"
    };

    html! {
        aside
            id="scratchpad-drawer"
            data-testid="scratchpad-drawer"
            data-open-initially=(if open_initially { "true" } else { "false" })
            class=(drawer_cls)
        {
            div class="cc-glass rounded-2xl p-4 flex flex-col h-full" {
                div class="flex items-center justify-between gap-2 pb-2 border-b border-base-300/60" {
                    div class="flex items-center gap-2.5" {
                        h2 class="text-base font-semibold text-base-content" { "Scratchpad" }
                        span
                            id="scratchpad-status"
                            data-testid="scratchpad-status"
                            data-save-state="saved"
                            role="status"
                            aria-live="polite"
                            class="text-xs cc-muted"
                        {
                            "Saved"
                        }
                    }
                    div class="flex items-center gap-1.5" {
                        button
                            type="submit"
                            form="scratchpad-form"
                            id="scratchpad-save"
                            data-testid="scratchpad-save"
                            class="btn btn-primary btn-xs"
                        {
                            "Save"
                        }
                        button
                            type="button"
                            id="scratchpad-close"
                            aria-label="Collapse scratchpad"
                            title="Collapse scratchpad"
                            data-testid="scratchpad-close"
                            class="btn btn-ghost btn-xs"
                        {
                            "✕"
                        }
                    }
                }
                div
                    id="scratchpad-conflict"
                    data-testid="scratchpad-conflict"
                    role="alert"
                    class="hidden rounded-xl border border-warning/40 bg-warning/10 p-2.5 mt-2"
                {
                    p class="text-xs font-semibold text-warning" {
                        "Scratchpad was updated in another tab."
                    }
                    div class="mt-1" {
                        span class="text-[11px] cc-muted" { "Latest saved version:" }
                        pre
                            id="scratchpad-server-preview"
                            data-testid="scratchpad-server-preview"
                            class="text-xs bg-base-200/80 rounded-lg p-2 max-h-28 overflow-auto whitespace-pre-wrap break-words mt-1"
                        {}
                    }
                    div class="flex items-center gap-2 mt-2" {
                        button
                            type="button"
                            id="scratchpad-load-latest"
                            data-testid="scratchpad-load-latest"
                            class="btn btn-xs btn-warning"
                        {
                            "Load latest"
                        }
                        button
                            type="button"
                            id="scratchpad-force-save"
                            data-testid="scratchpad-force-save"
                            class="btn btn-xs btn-outline btn-warning"
                        {
                            "Overwrite with mine"
                        }
                    }
                }
                form
                    id="scratchpad-form"
                    data-testid="scratchpad-form"
                    action="/tasks/scratchpad"
                    method="post"
                    class="flex flex-col flex-1"
                {
                    label for="scratchpad-editor" class="sr-only" { "Scratchpad note" }
                    textarea
                        id="scratchpad-editor"
                        name="content"
                        data-testid="scratchpad-editor"
                        data-version=(note.version)
                        placeholder="Quick thoughts, drafts, snippets…"
                        rows="16"
                        spellcheck="true"
                        class="textarea textarea-ghost w-full min-h-[48vh] text-sm leading-relaxed resize-y focus:outline-none focus:bg-transparent p-0 mt-2"
                    {
                        (note.content)
                    }
                    p class="text-[11px] cc-subtle mt-2" {
                        "Autosaves when you pause. Press ⌘S / Ctrl+S to save immediately."
                    }
                }
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub fn tasks_page(
    lists: &[TaskList],
    view: &str,
    active_list: Option<&TaskList>,
    incomplete_tasks: &[TaskItem],
    completed_tasks: &[TaskItem],
    sort: &str,
    scratchpad: &ScratchpadNote,
    sync_fingerprint: &str,
    scratchpad_open: bool,
    today: Option<Date>,
) -> Markup {
    let shell_cls = if scratchpad_open {
        "tasks-shell tasks-shell-with-scratchpad"
    } else {
        "tasks-shell"
    };

    html! {
        header {
            div class="flex flex-col gap-4 sm:flex-row sm:items-end sm:justify-between" {
                div class="space-y-1" {
                    h1 class="cc-page-title text-4xl font-semibold text-base-content" { "Tasks" }
                    p class="text-sm cc-muted" {
                        "Lists, due dates, recurring chores, and a quick scratchpad side-by-side."
                    }
                }
                div class="flex items-center gap-2 self-start sm:self-end" {
                    button
                        type="button"
                        id="scratchpad-toggle"
                        data-testid="scratchpad-toggle"
                        aria-expanded=(if scratchpad_open { "true" } else { "false" })
                        class="btn btn-sm btn-outline gap-2"
                    {
                        "Scratchpad"
                    }
                }
            }
        }
        div id="tasks-shell" data-testid="tasks-shell" class=(shell_cls) {
            (tasks_workspace(
                lists,
                view,
                active_list,
                incomplete_tasks,
                completed_tasks,
                sort,
                sync_fingerprint,
                "",
                "",
                today,
            ))
            (scratchpad_drawer(scratchpad, scratchpad_open))
        }
    }
}
