use std::collections::HashMap;

use rusqlite::Connection;

use crate::modules::finance::models::Account;
use crate::modules::finance::repository::account::AccountRepository;
use crate::modules::finance::repository::transaction::{
    NewTransactionRecord, TransactionRepository,
};
use crate::modules::finance::services::transaction::TransactionService;
use crate::platform::error::AppError;

pub const RECONCILIATION_LABEL: &str = "Balance adjustment";

#[derive(Clone, Debug)]
pub struct ReconciliationRow {
    pub account: Account,
    pub current_balance: i64,
}

pub struct ReconciliationService;

impl ReconciliationService {
    pub fn list_rows(conn: &Connection) -> Result<Vec<ReconciliationRow>, AppError> {
        let accounts: Vec<Account> = AccountRepository::list(conn)?
            .into_iter()
            .filter(|a| a.account_type == "net_worth" && !a.is_archived)
            .collect();
        let ids: Vec<i64> = accounts.iter().map(|a| a.id).collect();
        let balances = TransactionRepository::balances_by_account(conn, &ids)?;
        Ok(accounts
            .into_iter()
            .map(|acct| {
                let bal = balances.get(&acct.id).copied().unwrap_or(0);
                ReconciliationRow {
                    account: acct,
                    current_balance: bal,
                }
            })
            .collect())
    }

    pub fn create_adjustments(
        conn: &mut Connection,
        latest_balance_cents: &HashMap<i64, Option<i64>>,
        today_iso: &str,
    ) -> Result<usize, AppError> {
        let rows = Self::list_rows(conn)?;
        let mut adjustments = Vec::new();
        for row in rows {
            let Some(Some(latest_cents)) = latest_balance_cents.get(&row.account.id) else {
                continue;
            };
            let diff = latest_cents
                .checked_sub(row.current_balance)
                .ok_or_else(|| {
                    AppError::Validation("amount is outside the supported range".to_string())
                })?;
            if diff == 0 {
                continue;
            }
            adjustments.push(NewTransactionRecord {
                iso8601: today_iso.to_string(),
                date: today_iso.replace('-', "_"),
                amount: diff,
                label: RECONCILIATION_LABEL.to_string(),
                account_id: Some(row.account.id),
                account_label: row.account.label,
                category_id: None,
                category_label: String::new(),
            });
        }
        TransactionService::create_batch(conn, &adjustments)
    }
}
