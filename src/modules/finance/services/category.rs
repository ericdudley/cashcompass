use rusqlite::Connection;

use crate::modules::finance::models::Category;
use crate::modules::finance::repository::category::CategoryRepository;
use crate::modules::finance::repository::transaction::TransactionRepository;
use crate::platform::error::AppError;

pub struct CategoryService;

impl CategoryService {
    fn normalize_label(label: &str) -> Result<String, AppError> {
        let normalized = label.trim();
        if normalized.is_empty() {
            return Err(AppError::Validation(
                "category label is required".to_string(),
            ));
        }
        Ok(normalized.to_string())
    }

    pub fn list(conn: &Connection) -> Result<Vec<Category>, AppError> {
        CategoryRepository::list(conn)
    }

    pub fn get_by_id(conn: &Connection, id: i64) -> Result<Category, AppError> {
        CategoryRepository::get_by_id(conn, id)
    }

    pub fn create(conn: &Connection, label: &str) -> Result<Category, AppError> {
        let label = Self::normalize_label(label)?;
        CategoryRepository::create(conn, &label)
    }

    pub fn update_label(conn: &mut Connection, id: i64, label: &str) -> Result<(), AppError> {
        let label = Self::normalize_label(label)?;
        let tx = conn.transaction()?;
        CategoryRepository::update_label(&tx, id, &label)?;
        TransactionRepository::sync_category_label(&tx, id, &label)?;
        tx.commit()?;
        Ok(())
    }

    pub fn delete(conn: &mut Connection, id: i64) -> Result<(), AppError> {
        let tx = conn.transaction()?;
        TransactionRepository::clear_category(&tx, id)?;
        CategoryRepository::delete(&tx, id)?;
        tx.commit()?;
        Ok(())
    }
}
