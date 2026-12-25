use rusqlite::{params, Connection, OptionalExtension, Row};

use crate::modules::finance::models::Category;
use crate::platform::error::AppError;
use crate::platform::ids::generate_uid;

fn row_to_category(row: &Row<'_>) -> rusqlite::Result<Category> {
    Ok(Category {
        id: row.get("id")?,
        uid: row.get("uid")?,
        label: row.get("label")?,
        created_at: row
            .get::<_, Option<String>>("created_at")?
            .unwrap_or_default(),
        updated_at: row
            .get::<_, Option<String>>("updated_at")?
            .unwrap_or_default(),
    })
}

pub struct CategoryRepository;

impl CategoryRepository {
    pub fn list(conn: &Connection) -> Result<Vec<Category>, AppError> {
        let mut stmt = conn.prepare(
            "SELECT id, uid, label, created_at, updated_at FROM categories ORDER BY label ASC",
        )?;
        let rows = stmt
            .query_map([], row_to_category)?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    pub fn get_by_id(conn: &Connection, id: i64) -> Result<Category, AppError> {
        conn.query_row(
            "SELECT id, uid, label, created_at, updated_at FROM categories WHERE id = ?1",
            [id],
            row_to_category,
        )
        .optional()?
        .ok_or_else(|| AppError::NotFound(format!("category {id} not found")))
    }

    pub fn create(conn: &Connection, label: &str) -> Result<Category, AppError> {
        conn.execute(
            "INSERT INTO categories (uid, label) VALUES (?1, ?2)",
            params![generate_uid("cat"), label],
        )?;
        let id = conn.last_insert_rowid();
        Self::get_by_id(conn, id)
    }

    pub fn update_label(conn: &Connection, id: i64, label: &str) -> Result<(), AppError> {
        conn.execute(
            "UPDATE categories SET label = ?1, updated_at = datetime('now') WHERE id = ?2",
            params![label, id],
        )?;
        Ok(())
    }

    pub fn delete(conn: &Connection, id: i64) -> Result<(), AppError> {
        conn.execute("DELETE FROM categories WHERE id = ?1", [id])?;
        Ok(())
    }
}
