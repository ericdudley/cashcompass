use std::path::Path;
use std::time::Duration;

use r2d2::{ManageConnection, Pool, PooledConnection};
use rusqlite::Connection;

use crate::platform::error::AppError;

#[derive(Debug)]
enum DbTarget {
    File(String),
    Memory,
}

#[derive(Debug)]
pub struct SqliteConnectionManager {
    target: DbTarget,
}

impl SqliteConnectionManager {
    fn configure(conn: &Connection) -> Result<(), rusqlite::Error> {
        conn.busy_timeout(Duration::from_millis(5000))?;
        conn.pragma_update(None, "foreign_keys", "ON")?;
        Ok(())
    }
}

impl ManageConnection for SqliteConnectionManager {
    type Connection = Connection;
    type Error = rusqlite::Error;

    fn connect(&self) -> Result<Self::Connection, Self::Error> {
        let conn = match &self.target {
            DbTarget::File(path) => Connection::open(path)?,
            DbTarget::Memory => Connection::open_in_memory()?,
        };
        Self::configure(&conn)?;
        Ok(conn)
    }

    fn is_valid(&self, conn: &mut Self::Connection) -> Result<(), Self::Error> {
        conn.execute_batch("")
    }

    fn has_broken(&self, _conn: &mut Self::Connection) -> bool {
        false
    }
}

pub type DbConn = PooledConnection<SqliteConnectionManager>;

#[derive(Clone, Debug)]
pub struct Database {
    pool: Pool<SqliteConnectionManager>,
}

impl Database {
    pub fn open(path: &str) -> Result<Self, AppError> {
        if let Some(parent) = Path::new(path).parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent).map_err(|e| {
                    AppError::Internal(format!("failed to create db directory: {e}"))
                })?;
            }
        }
        // Enable WAL mode once before spawning the connection pool so parallel
        // pool initialization never contends on the database-level journal pragma.
        {
            let init_conn = Connection::open(path)?;
            init_conn.busy_timeout(Duration::from_millis(5000))?;
            init_conn.pragma_update(None, "journal_mode", "WAL")?;
        }
        let manager = SqliteConnectionManager {
            target: DbTarget::File(path.to_string()),
        };
        let pool = Pool::builder()
            .max_size(16)
            .build(manager)
            .map_err(|e| AppError::Pool(e.to_string()))?;
        Ok(Self { pool })
    }

    pub fn open_in_memory() -> Result<Self, AppError> {
        let manager = SqliteConnectionManager {
            target: DbTarget::Memory,
        };
        let pool = Pool::builder()
            .max_size(1)
            .build(manager)
            .map_err(|e| AppError::Pool(e.to_string()))?;
        Ok(Self { pool })
    }

    pub fn get_conn(&self) -> Result<DbConn, AppError> {
        self.pool.get().map_err(|e| AppError::Pool(e.to_string()))
    }

    pub fn with_conn<F, T>(&self, f: F) -> Result<T, AppError>
    where
        F: FnOnce(&mut Connection) -> Result<T, AppError>,
    {
        let mut conn = self.get_conn()?;
        f(&mut conn)
    }

    pub async fn run<F, T>(&self, f: F) -> Result<T, AppError>
    where
        F: FnOnce(&mut Connection) -> Result<T, AppError> + Send + 'static,
        T: Send + 'static,
    {
        let pool = self.pool.clone();
        tokio::task::spawn_blocking(move || {
            let mut conn = pool.get().map_err(|e| AppError::Pool(e.to_string()))?;
            f(&mut conn)
        })
        .await
        .map_err(|e| AppError::Internal(format!("blocking db task failed: {e}")))?
    }

    pub fn run_migrations(
        &self,
        migrations: &[(&str, &str)],
        namespace: Option<&str>,
    ) -> Result<(), AppError> {
        self.with_conn(|conn| {
            conn.execute_batch(
                "CREATE TABLE IF NOT EXISTS schema_migrations (
                    version TEXT PRIMARY KEY,
                    applied_at TEXT NOT NULL DEFAULT (datetime('now'))
                );",
            )?;

            for (stem, sql) in migrations {
                let version = match namespace {
                    Some(ns) => format!("{ns}:{stem}"),
                    None => (*stem).to_string(),
                };
                let exists: i64 = conn.query_row(
                    "SELECT COUNT(1) FROM schema_migrations WHERE version = ?1",
                    [&version],
                    |row| row.get(0),
                )?;
                if exists > 0 {
                    continue;
                }
                conn.execute_batch(sql)?;
                conn.execute(
                    "INSERT INTO schema_migrations (version) VALUES (?1)",
                    [&version],
                )?;
            }
            Ok(())
        })
    }
}
