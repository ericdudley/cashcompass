use jiff::civil::Date;
use rusqlite::Connection;

use crate::modules::tasks::models::{
    ScratchpadNote, SyncState, TaskItem, TaskList, TasksError, VALID_ALL_SORT_MODES,
    VALID_RECURRENCE_FREQS, VALID_SORT_MODES,
};
use crate::modules::tasks::recurrence::next_occurrence_date;
use crate::modules::tasks::repository::TasksRepository;

fn normalize_due_date(raw: Option<&str>) -> Result<Option<String>, TasksError> {
    let Some(raw) = raw else {
        return Ok(None);
    };
    let val = raw.trim();
    if val.is_empty() {
        return Ok(None);
    }
    let prefix = val
        .get(..10)
        .ok_or_else(|| TasksError::Validation(format!("Invalid due date: '{raw}'")))?;
    let parsed = prefix
        .parse::<Date>()
        .map_err(|_| TasksError::Validation(format!("Invalid due date: '{raw}'")))?;
    Ok(Some(parsed.to_string()))
}

fn normalize_recurrence(
    freq: Option<&str>,
    interval_raw: Option<&str>,
) -> Result<(Option<String>, i64), TasksError> {
    let Some(freq) = freq else {
        return Ok((None, 1));
    };
    let clean_freq = freq.trim().to_lowercase();
    if clean_freq.is_empty() || clean_freq == "none" {
        return Ok((None, 1));
    }
    if !VALID_RECURRENCE_FREQS.contains(&clean_freq.as_str()) {
        return Err(TasksError::Validation(format!(
            "Invalid recurrence frequency: '{freq}'"
        )));
    }

    let interval = match interval_raw.map(str::trim) {
        None | Some("") => 1,
        Some(s) => s.parse::<i64>().map_err(|_| {
            TasksError::Validation("Recurrence interval must be a positive integer".to_string())
        })?,
    };
    if !(1..=365).contains(&interval) {
        return Err(TasksError::Validation(
            "Recurrence interval must be between 1 and 365".to_string(),
        ));
    }
    Ok((Some(clean_freq), interval))
}

pub struct TasksService;

impl TasksService {
    // ---- Scratchpad ----

    pub fn get_scratchpad(conn: &Connection) -> Result<ScratchpadNote, TasksError> {
        TasksRepository::get_scratchpad(conn)
    }

    pub fn save_scratchpad(
        conn: &mut Connection,
        content: &str,
        expected_version: Option<i64>,
        force: bool,
    ) -> Result<ScratchpadNote, TasksError> {
        TasksRepository::save_scratchpad(conn, content, expected_version, force)
    }

    // ---- Lists ----

    pub fn get_lists(conn: &mut Connection) -> Result<Vec<TaskList>, TasksError> {
        let lists = TasksRepository::get_lists(conn)?;
        if lists.is_empty() {
            TasksRepository::ensure_defaults(conn)?;
            return TasksRepository::get_lists(conn);
        }
        Ok(lists)
    }

    pub fn get_list(conn: &Connection, list_id: &str) -> Result<Option<TaskList>, TasksError> {
        TasksRepository::get_list(conn, list_id)
    }

    pub fn create_list(conn: &mut Connection, name: &str) -> Result<TaskList, TasksError> {
        let clean = name.trim();
        if clean.is_empty() {
            return Err(TasksError::Validation("List name is required".to_string()));
        }
        if clean.chars().count() > 100 {
            return Err(TasksError::Validation(
                "List name must be 100 characters or fewer".to_string(),
            ));
        }
        TasksRepository::create_list(conn, clean)
    }

    pub fn update_list(
        conn: &mut Connection,
        list_id: &str,
        name: Option<&str>,
        sort_mode: Option<&str>,
        expected_version: Option<i64>,
        force: bool,
    ) -> Result<TaskList, TasksError> {
        let clean_name = match name {
            Some(n) => {
                let c = n.trim();
                if c.is_empty() {
                    return Err(TasksError::Validation("List name is required".to_string()));
                }
                if c.chars().count() > 100 {
                    return Err(TasksError::Validation(
                        "List name must be 100 characters or fewer".to_string(),
                    ));
                }
                Some(c.to_string())
            }
            None => None,
        };

        let clean_sort = match sort_mode {
            Some(s) => {
                let c = s.trim().to_lowercase();
                if !VALID_SORT_MODES.contains(&c.as_str()) {
                    return Err(TasksError::Validation(format!("Invalid sort mode: '{s}'")));
                }
                Some(c)
            }
            None => None,
        };

        TasksRepository::update_list(
            conn,
            list_id,
            clean_name.as_deref(),
            clean_sort.as_deref(),
            expected_version,
            force,
        )
    }

    pub fn delete_list(
        conn: &mut Connection,
        list_id: &str,
        expected_version: Option<i64>,
        force: bool,
    ) -> Result<(), TasksError> {
        let lists = Self::get_lists(conn)?;
        if lists.len() <= 1 {
            return Err(TasksError::Validation(
                "You must keep at least one task list".to_string(),
            ));
        }
        TasksRepository::delete_list(conn, list_id, expected_version, force)
    }

    pub fn reorder_tasks(
        conn: &mut Connection,
        list_id: &str,
        task_ids: &[String],
        expected_version: Option<i64>,
        force: bool,
    ) -> Result<TaskList, TasksError> {
        let cleaned: Vec<String> = task_ids
            .iter()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();
        TasksRepository::reorder_tasks(conn, list_id, &cleaned, expected_version, force)
    }

    pub fn delete_completed_in_list(
        conn: &mut Connection,
        list_id: &str,
    ) -> Result<usize, TasksError> {
        if TasksRepository::get_list(conn, list_id)?.is_none() {
            return Err(TasksError::NotFound(format!(
                "Task list not found: {list_id}"
            )));
        }
        TasksRepository::delete_completed_in_list(conn, list_id)
    }

    // ---- Tasks ----

    pub fn get_task(conn: &Connection, task_id: &str) -> Result<Option<TaskItem>, TasksError> {
        TasksRepository::get_task(conn, task_id)
    }

    pub fn get_tasks_for_list(
        conn: &Connection,
        list_id: &str,
        completed: bool,
        sort_mode: Option<&str>,
    ) -> Result<Vec<TaskItem>, TasksError> {
        let task_list = TasksRepository::get_list(conn, list_id)?
            .ok_or_else(|| TasksError::NotFound(format!("Task list not found: {list_id}")))?;
        let effective_sort = match sort_mode {
            Some(s) if VALID_SORT_MODES.contains(&s) => s,
            _ => task_list.sort_mode.as_str(),
        };
        TasksRepository::get_tasks_for_list(conn, list_id, completed, effective_sort)
    }

    pub fn get_all_incomplete_tasks(
        conn: &Connection,
        sort_mode: &str,
    ) -> Result<Vec<TaskItem>, TasksError> {
        let effective_sort = if VALID_ALL_SORT_MODES.contains(&sort_mode) {
            sort_mode
        } else {
            "due_date"
        };
        TasksRepository::get_all_incomplete_tasks(conn, effective_sort)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn create_task(
        conn: &mut Connection,
        list_id: &str,
        title: &str,
        notes: &str,
        due_date: Option<&str>,
        recurrence_freq: Option<&str>,
        recurrence_interval: Option<&str>,
        today: Date,
    ) -> Result<TaskItem, TasksError> {
        if TasksRepository::get_list(conn, list_id)?.is_none() {
            return Err(TasksError::NotFound(format!(
                "Task list not found: {list_id}"
            )));
        }
        let clean_title = title.trim();
        if clean_title.is_empty() {
            return Err(TasksError::Validation("Task title is required".to_string()));
        }
        if clean_title.chars().count() > 300 {
            return Err(TasksError::Validation(
                "Task title must be 300 characters or fewer".to_string(),
            ));
        }
        let clean_notes = notes.trim();
        let mut clean_due = normalize_due_date(due_date)?;
        let (clean_freq, clean_interval) =
            normalize_recurrence(recurrence_freq, recurrence_interval)?;
        if clean_freq.is_some() && clean_due.is_none() {
            clean_due = Some(today.to_string());
        }

        TasksRepository::create_task(
            conn,
            list_id,
            clean_title,
            clean_notes,
            clean_due.as_deref(),
            clean_freq.as_deref(),
            clean_interval,
            None,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub fn update_task(
        conn: &mut Connection,
        task_id: &str,
        list_id: Option<&str>,
        title: &str,
        notes: &str,
        due_date: Option<&str>,
        recurrence_freq: Option<&str>,
        recurrence_interval: Option<&str>,
        expected_version: Option<i64>,
        force: bool,
        today: Date,
    ) -> Result<TaskItem, TasksError> {
        let existing = TasksRepository::get_task(conn, task_id)?
            .ok_or_else(|| TasksError::NotFound(format!("Task not found: {task_id}")))?;

        let target_list_id = list_id
            .filter(|s| !s.is_empty())
            .unwrap_or(existing.list_id.as_str());
        if TasksRepository::get_list(conn, target_list_id)?.is_none() {
            return Err(TasksError::NotFound(format!(
                "Task list not found: {target_list_id}"
            )));
        }

        let clean_title = title.trim();
        if clean_title.is_empty() {
            return Err(TasksError::Validation("Task title is required".to_string()));
        }
        if clean_title.chars().count() > 300 {
            return Err(TasksError::Validation(
                "Task title must be 300 characters or fewer".to_string(),
            ));
        }
        let clean_notes = notes.trim();
        let mut clean_due = normalize_due_date(due_date)?;
        let (clean_freq, clean_interval) =
            normalize_recurrence(recurrence_freq, recurrence_interval)?;
        if clean_freq.is_some() && clean_due.is_none() {
            clean_due = Some(today.to_string());
        }

        TasksRepository::update_task(
            conn,
            task_id,
            target_list_id,
            clean_title,
            clean_notes,
            clean_due.as_deref(),
            clean_freq.as_deref(),
            clean_interval,
            expected_version,
            force,
        )
    }

    pub fn toggle_task(
        conn: &mut Connection,
        task_id: &str,
        expected_version: Option<i64>,
        force: bool,
        today: Date,
    ) -> Result<(TaskItem, Option<TaskItem>), TasksError> {
        let existing = TasksRepository::get_task(conn, task_id)?
            .ok_or_else(|| TasksError::NotFound(format!("Task not found: {task_id}")))?;

        let target_completed = !existing.completed;
        let updated = TasksRepository::set_task_completed(
            conn,
            task_id,
            target_completed,
            expected_version,
            force,
        )?;

        let spawned = if target_completed {
            if let Some(freq) = existing.recurrence_freq.as_deref() {
                let next_due = next_occurrence_date(
                    existing.due_date.as_deref(),
                    freq,
                    existing.recurrence_interval,
                    today,
                )?;
                Some(TasksRepository::create_task(
                    conn,
                    &existing.list_id,
                    &existing.title,
                    &existing.notes,
                    Some(&next_due),
                    Some(freq),
                    existing.recurrence_interval,
                    Some(existing.position),
                )?)
            } else {
                None
            }
        } else {
            None
        };

        Ok((updated, spawned))
    }

    pub fn delete_task(
        conn: &mut Connection,
        task_id: &str,
        expected_version: Option<i64>,
        force: bool,
    ) -> Result<TaskItem, TasksError> {
        TasksRepository::delete_task(conn, task_id, expected_version, force)
    }

    pub fn get_sync_state(conn: &Connection) -> Result<SyncState, TasksError> {
        TasksRepository::get_sync_state(conn)
    }
}
