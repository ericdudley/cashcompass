use std::collections::BTreeMap;

use rusqlite::{params, Connection, OptionalExtension, Row};

use crate::modules::tasks::models::{
    ConflictInfo, ScratchpadNote, SyncState, TaskItem, TaskList, TasksError, DEFAULT_LIST_NAME,
};
use crate::platform::ids::generate_uid;

fn row_to_list(row: &Row<'_>) -> rusqlite::Result<TaskList> {
    let incomplete_count = row.get::<_, i64>("incomplete_count").unwrap_or(0);
    Ok(TaskList {
        id: row.get("id")?,
        name: row.get("name")?,
        position: row.get("position")?,
        sort_mode: row.get("sort_mode")?,
        version: row.get("version")?,
        created_at: row.get("created_at")?,
        updated_at: row.get("updated_at")?,
        incomplete_count,
    })
}

fn row_to_task(row: &Row<'_>) -> rusqlite::Result<TaskItem> {
    let completed_int: i64 = row.get("completed")?;
    let list_name = row.get::<_, String>("list_name").unwrap_or_default();
    Ok(TaskItem {
        id: row.get("id")?,
        list_id: row.get("list_id")?,
        title: row.get("title")?,
        notes: row.get("notes")?,
        due_date: row.get("due_date")?,
        recurrence_freq: row.get("recurrence_freq")?,
        recurrence_interval: row.get("recurrence_interval")?,
        completed: completed_int != 0,
        completed_at: row.get("completed_at")?,
        position: row.get("position")?,
        version: row.get("version")?,
        created_at: row.get("created_at")?,
        updated_at: row.get("updated_at")?,
        list_name,
    })
}

pub struct TasksRepository;

impl TasksRepository {
    // ---- Seed & Reset ----

    pub fn ensure_defaults(conn: &mut Connection) -> Result<(), TasksError> {
        let tx = conn.transaction()?;
        tx.execute(
            "INSERT OR IGNORE INTO tasks_scratchpad (id, content, version) VALUES (1, '', 1)",
            [],
        )?;

        let legacy_table: Option<String> = tx
            .query_row(
                "SELECT name FROM sqlite_master WHERE type='table' AND name='scratchpad_notes'",
                [],
                |row| row.get(0),
            )
            .optional()?;

        if legacy_table.is_some() {
            let current: Option<(String, i64)> = tx
                .query_row(
                    "SELECT content, version FROM tasks_scratchpad WHERE id = 1",
                    [],
                    |row| Ok((row.get(0)?, row.get(1)?)),
                )
                .optional()?;
            if let Some((content, version)) = current {
                if content.is_empty() && version == 1 {
                    let legacy: Option<String> = tx
                        .query_row(
                            "SELECT content FROM scratchpad_notes WHERE id = 1",
                            [],
                            |row| row.get(0),
                        )
                        .optional()?;
                    if let Some(legacy_content) = legacy.filter(|s| !s.is_empty()) {
                        tx.execute(
                            "UPDATE tasks_scratchpad SET content = ?1, updated_at = datetime('now') WHERE id = 1",
                            [legacy_content],
                        )?;
                    }
                }
            }
        }

        let count: i64 = tx.query_row("SELECT COUNT(1) FROM tasks_lists", [], |row| row.get(0))?;
        if count == 0 {
            tx.execute(
                "INSERT INTO tasks_lists (id, name, position, sort_mode, version)
                 VALUES (?1, ?2, 0, 'manual', 1)",
                params![generate_uid("tlist"), DEFAULT_LIST_NAME],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn reset(conn: &mut Connection) -> Result<(), TasksError> {
        let tx = conn.transaction()?;
        tx.execute("DELETE FROM tasks_items", [])?;
        tx.execute("DELETE FROM tasks_lists", [])?;
        tx.execute(
            "INSERT INTO tasks_scratchpad (id, content, version, updated_at)
             VALUES (1, '', 1, datetime('now'))
             ON CONFLICT(id) DO UPDATE SET
                 content = '',
                 version = 1,
                 updated_at = datetime('now')",
            [],
        )?;
        tx.execute(
            "INSERT INTO tasks_lists (id, name, position, sort_mode, version)
             VALUES (?1, ?2, 0, 'manual', 1)",
            params![generate_uid("tlist"), DEFAULT_LIST_NAME],
        )?;
        tx.commit()?;
        Ok(())
    }

    // ---- Scratchpad ----

    pub fn get_scratchpad(conn: &Connection) -> Result<ScratchpadNote, TasksError> {
        let row: Option<ScratchpadNote> = conn
            .query_row(
                "SELECT content, version, updated_at FROM tasks_scratchpad WHERE id = 1",
                [],
                |row| {
                    Ok(ScratchpadNote {
                        content: row.get("content")?,
                        version: row.get("version")?,
                        updated_at: row.get("updated_at")?,
                    })
                },
            )
            .optional()?;

        if let Some(note) = row {
            return Ok(note);
        }

        conn.execute(
            "INSERT OR IGNORE INTO tasks_scratchpad (id, content, version) VALUES (1, '', 1)",
            [],
        )?;
        let note = conn.query_row(
            "SELECT content, version, updated_at FROM tasks_scratchpad WHERE id = 1",
            [],
            |row| {
                Ok(ScratchpadNote {
                    content: row.get("content")?,
                    version: row.get("version")?,
                    updated_at: row.get("updated_at")?,
                })
            },
        )?;
        Ok(note)
    }

    pub fn save_scratchpad(
        conn: &mut Connection,
        content: &str,
        expected_version: Option<i64>,
        force: bool,
    ) -> Result<ScratchpadNote, TasksError> {
        let _ = Self::get_scratchpad(conn)?;
        let Some(expected) = expected_version.filter(|_| !force) else {
            conn.execute(
                "UPDATE tasks_scratchpad
                 SET content = ?1, version = version + 1, updated_at = datetime('now')
                 WHERE id = 1",
                [content],
            )?;
            return Self::get_scratchpad(conn);
        };
        let affected = conn.execute(
            "UPDATE tasks_scratchpad
             SET content = ?1, version = version + 1, updated_at = datetime('now')
             WHERE id = 1 AND version = ?2",
            params![content, expected],
        )?;
        if affected == 0 {
            let latest = Self::get_scratchpad(conn)?;
            return Err(TasksError::Conflict(Box::new(ConflictInfo {
                entity_type: "scratchpad",
                entity_id: "1".to_string(),
                expected_version: expected,
                current_version: latest.version,
                current_scratchpad: Some(latest),
                current_task: None,
                current_list: None,
            })));
        }
        Self::get_scratchpad(conn)
    }

    // ---- Lists ----

    pub fn get_lists(conn: &Connection) -> Result<Vec<TaskList>, TasksError> {
        let mut stmt = conn.prepare(
            "SELECT l.*,
                    (SELECT COUNT(1) FROM tasks_items t WHERE t.list_id = l.id AND t.completed = 0) AS incomplete_count
             FROM tasks_lists l
             ORDER BY l.position ASC, l.created_at ASC",
        )?;
        let rows = stmt
            .query_map([], row_to_list)?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    pub fn get_list(conn: &Connection, list_id: &str) -> Result<Option<TaskList>, TasksError> {
        let list = conn
            .query_row(
                "SELECT l.*,
                        (SELECT COUNT(1) FROM tasks_items t WHERE t.list_id = l.id AND t.completed = 0) AS incomplete_count
                 FROM tasks_lists l
                 WHERE l.id = ?1",
                [list_id],
                row_to_list,
            )
            .optional()?;
        Ok(list)
    }

    pub fn create_list(conn: &mut Connection, name: &str) -> Result<TaskList, TasksError> {
        let max_pos: i64 = conn.query_row(
            "SELECT COALESCE(MAX(position), -1) FROM tasks_lists",
            [],
            |row| row.get(0),
        )?;
        let list_id = generate_uid("tlist");
        conn.execute(
            "INSERT INTO tasks_lists (id, name, position, sort_mode, version)
             VALUES (?1, ?2, ?3, 'manual', 1)",
            params![list_id, name, max_pos + 1],
        )?;
        Self::get_list(conn, &list_id)?
            .ok_or_else(|| TasksError::NotFound(format!("Task list not found: {list_id}")))
    }

    pub fn update_list(
        conn: &mut Connection,
        list_id: &str,
        name: Option<&str>,
        sort_mode: Option<&str>,
        expected_version: Option<i64>,
        force: bool,
    ) -> Result<TaskList, TasksError> {
        let existing = Self::get_list(conn, list_id)?
            .ok_or_else(|| TasksError::NotFound(format!("Task list not found: {list_id}")))?;

        let new_name = name.unwrap_or(&existing.name);
        let new_sort = sort_mode.unwrap_or(&existing.sort_mode);

        if let Some(expected) = expected_version.filter(|_| !force) {
            let affected = conn.execute(
                "UPDATE tasks_lists
                 SET name = ?1, sort_mode = ?2, version = version + 1, updated_at = datetime('now')
                 WHERE id = ?3 AND version = ?4",
                params![new_name, new_sort, list_id, expected],
            )?;
            if affected == 0 {
                let latest = Self::get_list(conn, list_id)?.ok_or_else(|| {
                    TasksError::NotFound(format!("Task list not found: {list_id}"))
                })?;
                return Err(TasksError::Conflict(Box::new(ConflictInfo {
                    entity_type: "task_list",
                    entity_id: list_id.to_string(),
                    expected_version: expected,
                    current_version: latest.version,
                    current_scratchpad: None,
                    current_task: None,
                    current_list: Some(latest),
                })));
            }
        } else {
            conn.execute(
                "UPDATE tasks_lists
                 SET name = ?1, sort_mode = ?2, version = version + 1, updated_at = datetime('now')
                 WHERE id = ?3",
                params![new_name, new_sort, list_id],
            )?;
        }

        Self::get_list(conn, list_id)?
            .ok_or_else(|| TasksError::NotFound(format!("Task list not found: {list_id}")))
    }

    pub fn delete_list(
        conn: &mut Connection,
        list_id: &str,
        expected_version: Option<i64>,
        force: bool,
    ) -> Result<(), TasksError> {
        if Self::get_list(conn, list_id)?.is_none() {
            return Err(TasksError::NotFound(format!(
                "Task list not found: {list_id}"
            )));
        }

        if let Some(expected) = expected_version.filter(|_| !force) {
            let affected = conn.execute(
                "DELETE FROM tasks_lists WHERE id = ?1 AND version = ?2",
                params![list_id, expected],
            )?;
            if affected == 0 {
                let latest = Self::get_list(conn, list_id)?.ok_or_else(|| {
                    TasksError::NotFound(format!("Task list not found: {list_id}"))
                })?;
                return Err(TasksError::Conflict(Box::new(ConflictInfo {
                    entity_type: "task_list",
                    entity_id: list_id.to_string(),
                    expected_version: expected,
                    current_version: latest.version,
                    current_scratchpad: None,
                    current_task: None,
                    current_list: Some(latest),
                })));
            }
        } else {
            conn.execute("DELETE FROM tasks_lists WHERE id = ?1", [list_id])?;
        }
        Ok(())
    }

    pub fn bump_list_version(conn: &Connection, list_id: &str) -> Result<(), TasksError> {
        conn.execute(
            "UPDATE tasks_lists SET version = version + 1, updated_at = datetime('now') WHERE id = ?1",
            [list_id],
        )?;
        Ok(())
    }

    // ---- Tasks ----

    pub fn get_task(conn: &Connection, task_id: &str) -> Result<Option<TaskItem>, TasksError> {
        let item = conn
            .query_row(
                "SELECT t.*, l.name AS list_name
                 FROM tasks_items t
                 JOIN tasks_lists l ON l.id = t.list_id
                 WHERE t.id = ?1",
                [task_id],
                row_to_task,
            )
            .optional()?;
        Ok(item)
    }

    pub fn get_tasks_for_list(
        conn: &Connection,
        list_id: &str,
        completed: bool,
        sort_mode: &str,
    ) -> Result<Vec<TaskItem>, TasksError> {
        let order_sql = if completed {
            "t.completed_at DESC, t.updated_at DESC"
        } else {
            match sort_mode {
                "due_date" => {
                    "CASE WHEN t.due_date IS NULL THEN 1 ELSE 0 END ASC, t.due_date ASC, t.position ASC, t.created_at ASC"
                }
                "title" => "LOWER(t.title) ASC, t.position ASC, t.created_at ASC",
                _ => "t.position ASC, t.created_at ASC",
            }
        };

        let sql = format!(
            "SELECT t.*, l.name AS list_name
             FROM tasks_items t
             JOIN tasks_lists l ON l.id = t.list_id
             WHERE t.list_id = ?1 AND t.completed = ?2
             ORDER BY {order_sql}"
        );
        let mut stmt = conn.prepare(&sql)?;
        let rows = stmt
            .query_map(params![list_id, if completed { 1 } else { 0 }], row_to_task)?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    pub fn get_all_incomplete_tasks(
        conn: &Connection,
        sort_mode: &str,
    ) -> Result<Vec<TaskItem>, TasksError> {
        let order_sql = match sort_mode {
            "title" => "LOWER(t.title) ASC, l.position ASC, t.position ASC",
            "list" => "l.position ASC, t.position ASC, t.created_at ASC",
            _ => {
                "CASE WHEN t.due_date IS NULL THEN 1 ELSE 0 END ASC, t.due_date ASC, l.position ASC, t.position ASC"
            }
        };

        let sql = format!(
            "SELECT t.*, l.name AS list_name
             FROM tasks_items t
             JOIN tasks_lists l ON l.id = t.list_id
             WHERE t.completed = 0
             ORDER BY {order_sql}"
        );
        let mut stmt = conn.prepare(&sql)?;
        let rows = stmt
            .query_map([], row_to_task)?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn create_task(
        conn: &mut Connection,
        list_id: &str,
        title: &str,
        notes: &str,
        due_date: Option<&str>,
        recurrence_freq: Option<&str>,
        recurrence_interval: i64,
        position: Option<i64>,
    ) -> Result<TaskItem, TasksError> {
        let tx = conn.transaction()?;
        let pos = match position {
            Some(p) => p,
            None => {
                let min_pos: Option<i64> = tx.query_row(
                    "SELECT MIN(position) FROM tasks_items WHERE list_id = ?1 AND completed = 0",
                    [list_id],
                    |row| row.get(0),
                )?;
                match min_pos {
                    Some(m) => m - 1,
                    None => 0,
                }
            }
        };

        let task_id = generate_uid("task");
        tx.execute(
            "INSERT INTO tasks_items (
                id, list_id, title, notes, due_date,
                recurrence_freq, recurrence_interval,
                completed, completed_at, position, version
             )
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 0, NULL, ?8, 1)",
            params![
                task_id,
                list_id,
                title,
                notes,
                due_date,
                recurrence_freq,
                recurrence_interval,
                pos,
            ],
        )?;
        Self::bump_list_version(&tx, list_id)?;
        tx.commit()?;

        Self::get_task(conn, &task_id)?
            .ok_or_else(|| TasksError::NotFound(format!("Task not found: {task_id}")))
    }

    #[allow(clippy::too_many_arguments)]
    pub fn update_task(
        conn: &mut Connection,
        task_id: &str,
        list_id: &str,
        title: &str,
        notes: &str,
        due_date: Option<&str>,
        recurrence_freq: Option<&str>,
        recurrence_interval: i64,
        expected_version: Option<i64>,
        force: bool,
    ) -> Result<TaskItem, TasksError> {
        let existing = Self::get_task(conn, task_id)?
            .ok_or_else(|| TasksError::NotFound(format!("Task not found: {task_id}")))?;

        let old_list_id = existing.list_id.clone();
        let tx = conn.transaction()?;

        let new_position = if list_id != old_list_id {
            let min_pos: Option<i64> = tx.query_row(
                "SELECT MIN(position) FROM tasks_items WHERE list_id = ?1 AND completed = 0",
                [list_id],
                |row| row.get(0),
            )?;
            match min_pos {
                Some(m) => m - 1,
                None => 0,
            }
        } else {
            existing.position
        };

        if let Some(expected) = expected_version.filter(|_| !force) {
            let affected = tx.execute(
                "UPDATE tasks_items
                 SET list_id = ?1, title = ?2, notes = ?3, due_date = ?4,
                     recurrence_freq = ?5, recurrence_interval = ?6,
                     position = ?7, version = version + 1, updated_at = datetime('now')
                 WHERE id = ?8 AND version = ?9",
                params![
                    list_id,
                    title,
                    notes,
                    due_date,
                    recurrence_freq,
                    recurrence_interval,
                    new_position,
                    task_id,
                    expected,
                ],
            )?;
            if affected == 0 {
                drop(tx);
                let latest = Self::get_task(conn, task_id)?
                    .ok_or_else(|| TasksError::NotFound(format!("Task not found: {task_id}")))?;
                return Err(TasksError::Conflict(Box::new(ConflictInfo {
                    entity_type: "task",
                    entity_id: task_id.to_string(),
                    expected_version: expected,
                    current_version: latest.version,
                    current_scratchpad: None,
                    current_task: Some(latest),
                    current_list: None,
                })));
            }
        } else {
            tx.execute(
                "UPDATE tasks_items
                 SET list_id = ?1, title = ?2, notes = ?3, due_date = ?4,
                     recurrence_freq = ?5, recurrence_interval = ?6,
                     position = ?7, version = version + 1, updated_at = datetime('now')
                 WHERE id = ?8",
                params![
                    list_id,
                    title,
                    notes,
                    due_date,
                    recurrence_freq,
                    recurrence_interval,
                    new_position,
                    task_id,
                ],
            )?;
        }

        Self::bump_list_version(&tx, &old_list_id)?;
        if list_id != old_list_id {
            Self::bump_list_version(&tx, list_id)?;
        }
        tx.commit()?;

        Self::get_task(conn, task_id)?
            .ok_or_else(|| TasksError::NotFound(format!("Task not found: {task_id}")))
    }

    pub fn set_task_completed(
        conn: &mut Connection,
        task_id: &str,
        completed: bool,
        expected_version: Option<i64>,
        force: bool,
    ) -> Result<TaskItem, TasksError> {
        let existing = Self::get_task(conn, task_id)?
            .ok_or_else(|| TasksError::NotFound(format!("Task not found: {task_id}")))?;

        let completed_int = if completed { 1 } else { 0 };
        let tx = conn.transaction()?;

        if let Some(expected) = expected_version.filter(|_| !force) {
            let affected = tx.execute(
                "UPDATE tasks_items
                 SET completed = ?1,
                     completed_at = CASE WHEN ?1 = 1 THEN datetime('now') ELSE NULL END,
                     version = version + 1,
                     updated_at = datetime('now')
                 WHERE id = ?2 AND version = ?3",
                params![completed_int, task_id, expected],
            )?;
            if affected == 0 {
                drop(tx);
                let latest = Self::get_task(conn, task_id)?
                    .ok_or_else(|| TasksError::NotFound(format!("Task not found: {task_id}")))?;
                return Err(TasksError::Conflict(Box::new(ConflictInfo {
                    entity_type: "task",
                    entity_id: task_id.to_string(),
                    expected_version: expected,
                    current_version: latest.version,
                    current_scratchpad: None,
                    current_task: Some(latest),
                    current_list: None,
                })));
            }
        } else {
            tx.execute(
                "UPDATE tasks_items
                 SET completed = ?1,
                     completed_at = CASE WHEN ?1 = 1 THEN datetime('now') ELSE NULL END,
                     version = version + 1,
                     updated_at = datetime('now')
                 WHERE id = ?2",
                params![completed_int, task_id],
            )?;
        }

        Self::bump_list_version(&tx, &existing.list_id)?;
        tx.commit()?;

        Self::get_task(conn, task_id)?
            .ok_or_else(|| TasksError::NotFound(format!("Task not found: {task_id}")))
    }

    pub fn delete_task(
        conn: &mut Connection,
        task_id: &str,
        expected_version: Option<i64>,
        force: bool,
    ) -> Result<TaskItem, TasksError> {
        let existing = Self::get_task(conn, task_id)?
            .ok_or_else(|| TasksError::NotFound(format!("Task not found: {task_id}")))?;

        let tx = conn.transaction()?;
        if let Some(expected) = expected_version.filter(|_| !force) {
            let affected = tx.execute(
                "DELETE FROM tasks_items WHERE id = ?1 AND version = ?2",
                params![task_id, expected],
            )?;
            if affected == 0 {
                drop(tx);
                let latest = Self::get_task(conn, task_id)?
                    .ok_or_else(|| TasksError::NotFound(format!("Task not found: {task_id}")))?;
                return Err(TasksError::Conflict(Box::new(ConflictInfo {
                    entity_type: "task",
                    entity_id: task_id.to_string(),
                    expected_version: expected,
                    current_version: latest.version,
                    current_scratchpad: None,
                    current_task: Some(latest),
                    current_list: None,
                })));
            }
        } else {
            tx.execute("DELETE FROM tasks_items WHERE id = ?1", [task_id])?;
        }

        Self::bump_list_version(&tx, &existing.list_id)?;
        tx.commit()?;
        Ok(existing)
    }

    pub fn delete_completed_in_list(
        conn: &mut Connection,
        list_id: &str,
    ) -> Result<usize, TasksError> {
        let tx = conn.transaction()?;
        let affected = tx.execute(
            "DELETE FROM tasks_items WHERE list_id = ?1 AND completed = 1",
            [list_id],
        )?;
        if affected > 0 {
            Self::bump_list_version(&tx, list_id)?;
        }
        tx.commit()?;
        Ok(affected)
    }

    pub fn reorder_tasks(
        conn: &mut Connection,
        list_id: &str,
        task_ids: &[String],
        expected_version: Option<i64>,
        force: bool,
    ) -> Result<TaskList, TasksError> {
        if Self::get_list(conn, list_id)?.is_none() {
            return Err(TasksError::NotFound(format!(
                "Task list not found: {list_id}"
            )));
        }

        let tx = conn.transaction()?;
        if !force {
            if let Some(expected) = expected_version {
                let affected = tx.execute(
                    "UPDATE tasks_lists
                     SET sort_mode = 'manual', version = version + 1, updated_at = datetime('now')
                     WHERE id = ?1 AND version = ?2",
                    params![list_id, expected],
                )?;
                if affected == 0 {
                    drop(tx);
                    let latest = Self::get_list(conn, list_id)?.ok_or_else(|| {
                        TasksError::NotFound(format!("Task list not found: {list_id}"))
                    })?;
                    return Err(TasksError::Conflict(Box::new(ConflictInfo {
                        entity_type: "task_list",
                        entity_id: list_id.to_string(),
                        expected_version: expected,
                        current_version: latest.version,
                        current_scratchpad: None,
                        current_task: None,
                        current_list: Some(latest),
                    })));
                }
            } else {
                tx.execute(
                    "UPDATE tasks_lists
                     SET sort_mode = 'manual', version = version + 1, updated_at = datetime('now')
                     WHERE id = ?1",
                    [list_id],
                )?;
            }
        } else {
            tx.execute(
                "UPDATE tasks_lists
                 SET sort_mode = 'manual', version = version + 1, updated_at = datetime('now')
                 WHERE id = ?1",
                [list_id],
            )?;
        }

        for (idx, tid) in task_ids.iter().enumerate() {
            tx.execute(
                "UPDATE tasks_items
                 SET position = ?1, updated_at = datetime('now')
                 WHERE id = ?2 AND list_id = ?3 AND completed = 0",
                params![idx as i64, tid, list_id],
            )?;
        }
        tx.commit()?;

        Self::get_list(conn, list_id)?
            .ok_or_else(|| TasksError::NotFound(format!("Task list not found: {list_id}")))
    }

    // ---- Sync State ----

    pub fn get_sync_state(conn: &Connection) -> Result<SyncState, TasksError> {
        let sp = Self::get_scratchpad(conn)?;
        let mut stmt = conn
            .prepare("SELECT id, version FROM tasks_lists ORDER BY position ASC, created_at ASC")?;
        let ordered_lists: Vec<(String, i64)> = stmt
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
            .collect::<Result<Vec<_>, _>>()?;

        let lists_part = ordered_lists
            .iter()
            .map(|(k, v)| format!("{k}:{v}"))
            .collect::<Vec<_>>()
            .join(",");

        let mut list_versions = BTreeMap::new();
        for (k, v) in ordered_lists {
            list_versions.insert(k, v);
        }

        let (cnt, ver_sum): (i64, i64) = conn.query_row(
            "SELECT COUNT(1) AS cnt, COALESCE(SUM(version), 0) AS ver_sum FROM tasks_items",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )?;

        let fingerprint = format!("lists:{lists_part}|tasks:{cnt}:{ver_sum}");

        Ok(SyncState {
            scratchpad_version: sp.version,
            list_versions,
            tasks_fingerprint: fingerprint,
        })
    }
}
