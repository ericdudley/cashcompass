use jiff::civil::Date;
use rusqlite::Connection;

use crate::modules::finance::models::{
    AccountMonthBalance, ExpenseMonthCategoryTotal, MonthSum, Transaction, TransactionFilter,
};
use crate::modules::finance::repository::transaction::{
    NewTransactionRecord, TransactionRepository,
};
use crate::platform::error::AppError;

pub struct TransactionService;

impl TransactionService {
    fn normalize_label(label: &str) -> Result<String, AppError> {
        let normalized = label.trim();
        if normalized.is_empty() {
            return Err(AppError::Validation(
                "transaction label is required".to_string(),
            ));
        }
        Ok(normalized.to_string())
    }

    fn normalize_amount(amount: i64) -> Result<i64, AppError> {
        if amount == 0 {
            return Err(AppError::Validation(
                "transaction amount must be non-zero".to_string(),
            ));
        }
        Ok(amount)
    }

    fn normalize_date(iso8601: &str, date: &str) -> Result<(String, String), AppError> {
        let iso_trimmed = iso8601.trim();
        let storage_date = date.trim();
        if iso_trimmed.is_empty() || storage_date.is_empty() {
            return Err(AppError::Validation(
                "transaction date is required".to_string(),
            ));
        }
        let iso_date = iso_trimmed.get(..10).ok_or_else(|| {
            AppError::Validation("transaction date must be YYYY-MM-DD".to_string())
        })?;
        iso_date
            .parse::<Date>()
            .map_err(|_| AppError::Validation("transaction date must be YYYY-MM-DD".to_string()))?;
        if storage_date != iso_date.replace('-', "_") {
            return Err(AppError::Validation(
                "transaction date is invalid".to_string(),
            ));
        }
        Ok((iso_date.to_string(), storage_date.to_string()))
    }

    fn require_account(
        account_id: Option<i64>,
        account_label: &str,
    ) -> Result<(i64, String), AppError> {
        let trimmed = account_label.trim();
        let Some(aid) = account_id else {
            return Err(AppError::Validation(
                "transaction account is required".to_string(),
            ));
        };
        if trimmed.is_empty() {
            return Err(AppError::Validation(
                "transaction account is required".to_string(),
            ));
        }
        Ok((aid, trimmed.to_string()))
    }

    pub fn list(conn: &Connection, f: &TransactionFilter) -> Result<Vec<Transaction>, AppError> {
        TransactionRepository::list(conn, f)
    }

    pub fn get_by_id(conn: &Connection, id: i64) -> Result<Transaction, AppError> {
        TransactionRepository::get_by_id(conn, id)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn create(
        conn: &Connection,
        iso8601: &str,
        date: &str,
        amount: i64,
        label: &str,
        account_id: Option<i64>,
        account_label: &str,
        category_id: Option<i64>,
        category_label: &str,
    ) -> Result<Transaction, AppError> {
        let (iso, ymd) = Self::normalize_date(iso8601, date)?;
        let label = Self::normalize_label(label)?;
        let amount = Self::normalize_amount(amount)?;
        let (aid, alabel) = Self::require_account(account_id, account_label)?;
        let rec = NewTransactionRecord {
            iso8601: iso,
            date: ymd,
            amount,
            label,
            account_id: Some(aid),
            account_label: alabel,
            category_id,
            category_label: category_label.to_string(),
        };
        TransactionRepository::create(conn, &rec)
    }

    pub fn create_batch(
        conn: &mut Connection,
        records: &[NewTransactionRecord],
    ) -> Result<usize, AppError> {
        let mut normalized = Vec::with_capacity(records.len());
        for rec in records {
            let (iso, ymd) = Self::normalize_date(&rec.iso8601, &rec.date)?;
            let amount = Self::normalize_amount(rec.amount)?;
            let label = Self::normalize_label(&rec.label)?;
            let (aid, alabel) = Self::require_account(rec.account_id, &rec.account_label)?;
            normalized.push(NewTransactionRecord {
                iso8601: iso,
                date: ymd,
                amount,
                label,
                account_id: Some(aid),
                account_label: alabel,
                category_id: rec.category_id,
                category_label: rec.category_label.clone(),
            });
        }
        TransactionRepository::create_many(conn, &normalized)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn update(
        conn: &Connection,
        id: i64,
        iso8601: &str,
        date: &str,
        amount: i64,
        label: &str,
        account_id: Option<i64>,
        account_label: &str,
        category_id: Option<i64>,
        category_label: &str,
    ) -> Result<(), AppError> {
        let (iso, ymd) = Self::normalize_date(iso8601, date)?;
        let label = Self::normalize_label(label)?;
        let amount = Self::normalize_amount(amount)?;
        let (aid, alabel) = Self::require_account(account_id, account_label)?;
        TransactionRepository::update(
            conn,
            id,
            &iso,
            &ymd,
            amount,
            &label,
            aid,
            &alabel,
            category_id,
            category_label,
        )
    }

    pub fn delete(conn: &Connection, id: i64) -> Result<(), AppError> {
        TransactionRepository::delete(conn, id)
    }

    pub fn sum_by_month(
        conn: &Connection,
        account_type: &str,
        date_from: &str,
        date_to: &str,
    ) -> Result<Vec<MonthSum>, AppError> {
        TransactionRepository::sum_by_month(conn, account_type, date_from, date_to)
    }

    pub fn balances_by_month(
        conn: &Connection,
        account_ids: &[i64],
    ) -> Result<Vec<AccountMonthBalance>, AppError> {
        TransactionRepository::balances_by_month(conn, account_ids)
    }

    pub fn expense_monthly_by_category(
        conn: &Connection,
        f: &TransactionFilter,
    ) -> Result<Vec<ExpenseMonthCategoryTotal>, AppError> {
        TransactionRepository::expense_monthly_by_category(conn, f)
    }

    pub fn expense_sum(conn: &Connection, f: &TransactionFilter) -> Result<i64, AppError> {
        TransactionRepository::expense_sum(conn, f)
    }
}
