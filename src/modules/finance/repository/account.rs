use rusqlite::{params, Connection, OptionalExtension, Row};

use crate::modules::finance::models::Account;
use crate::platform::error::AppError;
use crate::platform::ids::generate_uid;

fn row_to_account(row: &Row<'_>) -> rusqlite::Result<Account> {
    let archived: i64 = row.get("is_archived")?;
    Ok(Account {
        id: row.get("id")?,
        uid: row.get("uid")?,
        label: row.get("label")?,
        account_type: row.get("account_type")?,
        is_archived: archived != 0,
        created_at: row
            .get::<_, Option<String>>("created_at")?
            .unwrap_or_default(),
        updated_at: row
            .get::<_, Option<String>>("updated_at")?
            .unwrap_or_default(),
    })
}

pub struct AccountRepository;

impl AccountRepository {
    pub fn list(conn: &Connection) -> Result<Vec<Account>, AppError> {
        let mut stmt = conn.prepare(
            "SELECT id, uid, label, account_type, is_archived, created_at, updated_at
             FROM accounts
             ORDER BY is_archived ASC, label ASC",
        )?;
        let rows = stmt
            .query_map([], row_to_account)?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    pub fn get_by_id(conn: &Connection, id: i64) -> Result<Account, AppError> {
        conn.query_row(
            "SELECT id, uid, label, account_type, is_archived, created_at, updated_at
             FROM accounts
             WHERE id = ?1",
            [id],
            row_to_account,
        )
        .optional()?
        .ok_or_else(|| AppError::NotFound(format!("account {id} not found")))
    }

    pub fn create(conn: &Connection, label: &str, account_type: &str) -> Result<Account, AppError> {
        conn.execute(
            "INSERT INTO accounts (uid, label, account_type) VALUES (?1, ?2, ?3)",
            params![generate_uid("acct"), label, account_type],
        )?;
        let id = conn.last_insert_rowid();
        Self::get_by_id(conn, id)
    }

    pub fn update_label(conn: &Connection, id: i64, label: &str) -> Result<(), AppError> {
        conn.execute(
            "UPDATE accounts SET label = ?1, updated_at = datetime('now') WHERE id = ?2",
            params![label, id],
        )?;
        Ok(())
    }

    pub fn update_type(conn: &Connection, id: i64, account_type: &str) -> Result<(), AppError> {
        conn.execute(
            "UPDATE accounts SET account_type = ?1, updated_at = datetime('now') WHERE id = ?2",
            params![account_type, id],
        )?;
        Ok(())
    }

    pub fn set_archived(conn: &Connection, id: i64, archived: bool) -> Result<(), AppError> {
        conn.execute(
            "UPDATE accounts SET is_archived = ?1, updated_at = datetime('now') WHERE id = ?2",
            params![if archived { 1 } else { 0 }, id],
        )?;
        Ok(())
    }

    pub fn delete(conn: &Connection, id: i64) -> Result<(), AppError> {
        conn.execute("DELETE FROM accounts WHERE id = ?1", [id])?;
        Ok(())
    }
}
