pub mod components;
pub mod models;
pub mod recurrence;
pub mod repository;
pub mod routes;
pub mod service;

use axum::Router;

use crate::modules::tasks::repository::TasksRepository;
use crate::platform::db::Database;
use crate::platform::error::AppError;
use crate::platform::module::ModuleDescriptor;
use crate::AppState;

pub const MIGRATIONS: &[(&str, &str)] =
    &[("0001-initial", include_str!("migrations/0001-initial.sql"))];

pub fn module_descriptor() -> ModuleDescriptor {
    ModuleDescriptor {
        id: "tasks",
        name: "Tasks",
        description: "Task lists with due dates, recurring chores, and a collapsible scratchpad.",
        base_path: "/tasks",
        entry_path: "/tasks",
        nav_items: Vec::new(),
        styles: vec!["tasks.css"],
        scripts: vec!["tasks.js"],
        badge: "",
    }
}

pub fn init(db: &Database) -> Result<(), AppError> {
    db.run_migrations(MIGRATIONS, Some("tasks"))?;
    db.with_conn(|conn| {
        TasksRepository::ensure_defaults(conn).map_err(|e| AppError::Internal(e.to_string()))
    })
}

pub fn reset(db: &Database) -> Result<(), AppError> {
    db.with_conn(|conn| TasksRepository::reset(conn).map_err(|e| AppError::Internal(e.to_string())))
}

pub fn router() -> Router<AppState> {
    routes::router()
}
