use std::collections::BTreeMap;

use serde::Serialize;
use thiserror::Error;

use crate::platform::error::AppError;

pub const VALID_SORT_MODES: &[&str] = &["manual", "due_date", "title"];
pub const VALID_ALL_SORT_MODES: &[&str] = &["due_date", "title", "list"];
pub const VALID_RECURRENCE_FREQS: &[&str] = &["daily", "weekly", "monthly", "yearly"];
pub const DEFAULT_LIST_NAME: &str = "My Tasks";

#[derive(Clone, Debug, Serialize)]
pub struct TaskList {
    pub id: String,
    pub name: String,
    pub position: i64,
    pub sort_mode: String,
    pub version: i64,
    pub created_at: String,
    pub updated_at: String,
    pub incomplete_count: i64,
}

#[derive(Clone, Debug, Serialize)]
pub struct TaskItem {
    pub id: String,
    pub list_id: String,
    pub title: String,
    pub notes: String,
    pub due_date: Option<String>,
    pub recurrence_freq: Option<String>,
    pub recurrence_interval: i64,
    pub completed: bool,
    pub completed_at: Option<String>,
    pub position: i64,
    pub version: i64,
    pub created_at: String,
    pub updated_at: String,
    pub list_name: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct ScratchpadNote {
    pub content: String,
    pub version: i64,
    pub updated_at: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct SyncState {
    pub scratchpad_version: i64,
    pub list_versions: BTreeMap<String, i64>,
    pub tasks_fingerprint: String,
}

#[derive(Debug)]
pub struct ConflictInfo {
    pub entity_type: &'static str,
    pub entity_id: String,
    pub expected_version: i64,
    pub current_version: i64,
    pub current_scratchpad: Option<ScratchpadNote>,
    pub current_task: Option<TaskItem>,
    pub current_list: Option<TaskList>,
}

#[derive(Debug, Error)]
pub enum TasksError {
    #[error("{0}")]
    Validation(String),

    #[error("{0}")]
    NotFound(String),

    #[error(
        "Version conflict on {} {}: expected v{}, current v{}",
        .0.entity_type,
        .0.entity_id,
        .0.expected_version,
        .0.current_version
    )]
    Conflict(Box<ConflictInfo>),

    #[error("database error: {0}")]
    Db(#[from] rusqlite::Error),

    #[error("platform error: {0}")]
    Platform(#[from] AppError),
}
