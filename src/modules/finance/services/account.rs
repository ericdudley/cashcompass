use rusqlite::Connection;

use crate::modules::finance::models::Account;
use crate::modules::finance::repository::account::AccountRepository;
use crate::modules::finance::repository::transaction::TransactionRepository;
use crate::platform::error::AppError;

pub struct AccountService;

impl AccountService {
    fn normalize_label(label: &str) -> Result<String, AppError> {
        let normalized = label.trim();
        if normalized.is_empty() {
            return Err(AppError::Validation(
                "account label is required".to_string(),
            ));
        }
        Ok(normalized.to_string())
    }

    pub fn list(conn: &Connection) -> Result<Vec<Account>, AppError> {
        AccountRepository::list(conn)
    }

    pub fn get_by_id(conn: &Connection, id: i64) -> Result<Account, AppError> {
        AccountRepository::get_by_id(conn, id)
    }

    pub fn create(conn: &Connection, label: &str, account_type: &str) -> Result<Account, AppError> {
        let label = Self::normalize_label(label)?;
        AccountRepository::create(conn, &label, account_type)
    }

    pub fn update_label(conn: &mut Connection, id: i64, label: &str) -> Result<(), AppError> {
        let label = Self::normalize_label(label)?;
        let tx = conn.transaction()?;
        AccountRepository::update_label(&tx, id, &label)?;
        TransactionRepository::sync_account_label(&tx, id, &label)?;
        tx.commit()?;
        Ok(())
    }

    pub fn update_type(conn: &Connection, id: i64, account_type: &str) -> Result<(), AppError> {
        AccountRepository::update_type(conn, id, account_type)
    }

    pub fn toggle_archived(conn: &Connection, id: i64) -> Result<Account, AppError> {
        let acct = AccountRepository::get_by_id(conn, id)?;
        AccountRepository::set_archived(conn, id, !acct.is_archived)?;
        AccountRepository::get_by_id(conn, id)
    }

    pub fn delete(conn: &Connection, id: i64) -> Result<(), AppError> {
        if TransactionRepository::has_account_transactions(conn, id)? {
            return Err(AppError::Validation(
                "This account contains transactions. Archive it or move its transactions before deleting it.".to_string(),
            ));
        }
        AccountRepository::delete(conn, id)
    }
}
