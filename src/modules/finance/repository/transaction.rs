use std::collections::HashMap;

use rusqlite::types::Value as SqlValue;
use rusqlite::{params, params_from_iter, Connection, OptionalExtension, Row};

use crate::modules::finance::models::{
    AccountMonthBalance, ExpenseMonthCategoryTotal, MonthSum, Transaction, TransactionFilter,
};
use crate::platform::error::AppError;
use crate::platform::ids::generate_uid;

const COLS: &str = "
    t.id,
    t.uid,
    t.iso8601,
    t.yyyy_mm_dd,
    t.amount,
    t.label,
    t.account_id,
    a.uid AS account_uid,
    t.account_label,
    t.category_id,
    c.uid AS category_uid,
    t.category_label,
    t.created_at,
    t.updated_at
";

fn row_to_txn(row: &Row<'_>) -> rusqlite::Result<Transaction> {
    Ok(Transaction {
        id: row.get("id")?,
        uid: row.get::<_, Option<String>>("uid")?.unwrap_or_default(),
        iso8601: row.get::<_, Option<String>>("iso8601")?.unwrap_or_default(),
        date: row
            .get::<_, Option<String>>("yyyy_mm_dd")?
            .unwrap_or_default(),
        amount: row.get("amount")?,
        label: row.get::<_, Option<String>>("label")?.unwrap_or_default(),
        account_id: row.get("account_id")?,
        account_uid: row.get("account_uid")?,
        account_label: row
            .get::<_, Option<String>>("account_label")?
            .unwrap_or_default(),
        category_id: row.get("category_id")?,
        category_uid: row.get("category_uid")?,
        category_label: row
            .get::<_, Option<String>>("category_label")?
            .unwrap_or_default(),
        created_at: row
            .get::<_, Option<String>>("created_at")?
            .unwrap_or_default(),
        updated_at: row
            .get::<_, Option<String>>("updated_at")?
            .unwrap_or_default(),
    })
}

pub struct NewTransactionRecord {
    pub iso8601: String,
    pub date: String,
    pub amount: i64,
    pub label: String,
    pub account_id: Option<i64>,
    pub account_label: String,
    pub category_id: Option<i64>,
    pub category_label: String,
}

pub struct TransactionRepository;

impl TransactionRepository {
    fn append_filter_where(sql: &mut String, args: &mut Vec<SqlValue>, f: &TransactionFilter) {
        if !f.date_from.is_empty() {
            sql.push_str(" AND t.yyyy_mm_dd >= ?");
            args.push(SqlValue::Text(f.date_from.clone()));
        }
        if !f.date_to.is_empty() {
            sql.push_str(" AND t.yyyy_mm_dd <= ?");
            args.push(SqlValue::Text(f.date_to.clone()));
        }
        if !f.label.is_empty() {
            sql.push_str(" AND t.label LIKE ?");
            args.push(SqlValue::Text(format!("%{}%", f.label)));
        }
        if !f.account_ids.is_empty() {
            let placeholders = vec!["?"; f.account_ids.len()].join(",");
            sql.push_str(&format!(" AND t.account_id IN ({placeholders})"));
            for &id in &f.account_ids {
                args.push(SqlValue::Integer(id));
            }
        }
        if !f.category_ids.is_empty() {
            let non_zero: Vec<i64> = f.category_ids.iter().copied().filter(|&c| c != 0).collect();
            let has_zero = f.category_ids.contains(&0);
            let mut conds = Vec::new();
            if !non_zero.is_empty() {
                let placeholders = vec!["?"; non_zero.len()].join(",");
                conds.push(format!("t.category_id IN ({placeholders})"));
                for id in non_zero {
                    args.push(SqlValue::Integer(id));
                }
            }
            if has_zero {
                conds.push("t.category_id IS NULL".to_string());
            }
            if !conds.is_empty() {
                sql.push_str(&format!(" AND ({})", conds.join(" OR ")));
            }
        }
        if !f.account_type.is_empty() {
            sql.push_str(" AND t.account_id IN (SELECT id FROM accounts WHERE account_type = ?)");
            args.push(SqlValue::Text(f.account_type.clone()));
        }
    }

    pub fn list(conn: &Connection, f: &TransactionFilter) -> Result<Vec<Transaction>, AppError> {
        let mut sql = format!(
            "SELECT {COLS}
             FROM transactions t
             LEFT JOIN accounts a ON t.account_id = a.id
             LEFT JOIN categories c ON t.category_id = c.id
             WHERE 1=1"
        );
        let mut args: Vec<SqlValue> = Vec::new();
        Self::append_filter_where(&mut sql, &mut args, f);

        sql.push_str(" ORDER BY t.yyyy_mm_dd DESC, t.id DESC");
        let mut stmt = conn.prepare(&sql)?;
        let rows = stmt
            .query_map(params_from_iter(args.iter()), row_to_txn)?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    pub fn expense_monthly_by_category(
        conn: &Connection,
        f: &TransactionFilter,
    ) -> Result<Vec<ExpenseMonthCategoryTotal>, AppError> {
        let mut sql = "SELECT
                replace(substr(t.yyyy_mm_dd, 1, 7), '_', '-') AS month,
                t.category_id AS category_id,
                CASE
                    WHEN t.category_label IS NULL OR t.category_label = '' THEN 'Uncategorized'
                    ELSE t.category_label
                END AS category_label,
                SUM(-t.amount) AS total_cents,
                SUM(CASE WHEN t.amount < 0 THEN -t.amount ELSE 0 END) AS positive_cents
             FROM transactions t
             WHERE length(t.yyyy_mm_dd) >= 7"
            .to_string();
        let mut args: Vec<SqlValue> = Vec::new();
        Self::append_filter_where(&mut sql, &mut args, f);
        sql.push_str(
            " GROUP BY month, t.category_id, category_label ORDER BY month ASC, category_label ASC",
        );

        let mut stmt = conn.prepare(&sql)?;
        let rows = stmt
            .query_map(params_from_iter(args.iter()), |row| {
                Ok(ExpenseMonthCategoryTotal {
                    month: row.get("month")?,
                    category_id: row.get("category_id")?,
                    category_label: row.get("category_label")?,
                    total_cents: row.get("total_cents")?,
                    positive_cents: row.get("positive_cents")?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    pub fn expense_sum(conn: &Connection, f: &TransactionFilter) -> Result<i64, AppError> {
        let mut sql = "SELECT COALESCE(SUM(-t.amount), 0) AS total
             FROM transactions t
             WHERE 1=1"
            .to_string();
        let mut args: Vec<SqlValue> = Vec::new();
        Self::append_filter_where(&mut sql, &mut args, f);

        let total: i64 = conn.query_row(&sql, params_from_iter(args.iter()), |row| row.get(0))?;
        Ok(total)
    }

    pub fn list_all(conn: &Connection) -> Result<Vec<Transaction>, AppError> {
        let sql = format!(
            "SELECT {COLS}
             FROM transactions t
             LEFT JOIN accounts a ON t.account_id = a.id
             LEFT JOIN categories c ON t.category_id = c.id
             ORDER BY t.id ASC"
        );
        let mut stmt = conn.prepare(&sql)?;
        let rows = stmt
            .query_map([], row_to_txn)?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    pub fn get_by_id(conn: &Connection, id: i64) -> Result<Transaction, AppError> {
        let sql = format!(
            "SELECT {COLS}
             FROM transactions t
             LEFT JOIN accounts a ON t.account_id = a.id
             LEFT JOIN categories c ON t.category_id = c.id
             WHERE t.id = ?1"
        );
        conn.query_row(&sql, [id], row_to_txn)
            .optional()?
            .ok_or_else(|| AppError::NotFound(format!("transaction {id} not found")))
    }

    fn insert_one(conn: &Connection, rec: &NewTransactionRecord) -> Result<i64, AppError> {
        conn.execute(
            "INSERT INTO transactions (
                uid, iso8601, yyyy_mm_dd, amount, label,
                account_id, account_label, category_id, category_label
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![
                generate_uid("txn"),
                rec.iso8601,
                rec.date,
                rec.amount,
                rec.label,
                rec.account_id,
                rec.account_label,
                rec.category_id,
                rec.category_label,
            ],
        )?;
        Ok(conn.last_insert_rowid())
    }

    pub fn create(conn: &Connection, rec: &NewTransactionRecord) -> Result<Transaction, AppError> {
        let id = Self::insert_one(conn, rec)?;
        Self::get_by_id(conn, id)
    }

    pub fn create_many(
        conn: &mut Connection,
        records: &[NewTransactionRecord],
    ) -> Result<usize, AppError> {
        if records.is_empty() {
            return Ok(0);
        }
        let tx = conn.transaction()?;
        for rec in records {
            Self::insert_one(&tx, rec)?;
        }
        tx.commit()?;
        Ok(records.len())
    }

    pub fn has_account_transactions(conn: &Connection, account_id: i64) -> Result<bool, AppError> {
        let found: Option<i64> = conn
            .query_row(
                "SELECT 1 FROM transactions WHERE account_id = ?1 LIMIT 1",
                [account_id],
                |row| row.get(0),
            )
            .optional()?;
        Ok(found.is_some())
    }

    #[allow(clippy::too_many_arguments)]
    pub fn update(
        conn: &Connection,
        id: i64,
        iso8601: &str,
        date: &str,
        amount: i64,
        label: &str,
        account_id: i64,
        account_label: &str,
        category_id: Option<i64>,
        category_label: &str,
    ) -> Result<(), AppError> {
        conn.execute(
            "UPDATE transactions
             SET iso8601 = ?1, yyyy_mm_dd = ?2, amount = ?3, label = ?4,
                 account_id = ?5, account_label = ?6, category_id = ?7, category_label = ?8,
                 updated_at = datetime('now')
             WHERE id = ?9",
            params![
                iso8601,
                date,
                amount,
                label,
                account_id,
                account_label,
                category_id,
                category_label,
                id,
            ],
        )?;
        Ok(())
    }

    pub fn delete(conn: &Connection, id: i64) -> Result<(), AppError> {
        conn.execute("DELETE FROM transactions WHERE id = ?1", [id])?;
        Ok(())
    }

    pub fn sum_by_month(
        conn: &Connection,
        account_type: &str,
        date_from: &str,
        date_to: &str,
    ) -> Result<Vec<MonthSum>, AppError> {
        let mut sql =
            "SELECT replace(substr(t.yyyy_mm_dd, 1, 7), '_', '-') AS month, SUM(t.amount) AS total
             FROM transactions t
             JOIN accounts a ON t.account_id = a.id
             WHERE a.account_type = ?"
                .to_string();
        let mut args: Vec<SqlValue> = vec![SqlValue::Text(account_type.to_string())];
        if !date_from.is_empty() {
            sql.push_str(" AND t.yyyy_mm_dd >= ?");
            args.push(SqlValue::Text(date_from.to_string()));
        }
        if !date_to.is_empty() {
            sql.push_str(" AND t.yyyy_mm_dd <= ?");
            args.push(SqlValue::Text(date_to.to_string()));
        }
        sql.push_str(" GROUP BY month ORDER BY month DESC");
        let mut stmt = conn.prepare(&sql)?;
        let rows = stmt
            .query_map(params_from_iter(args.iter()), |row| {
                Ok(MonthSum {
                    month: row.get("month")?,
                    amount: row.get("total")?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    pub fn balances_by_month(
        conn: &Connection,
        account_ids: &[i64],
    ) -> Result<Vec<AccountMonthBalance>, AppError> {
        if account_ids.is_empty() {
            return Ok(Vec::new());
        }
        let placeholders = vec!["?"; account_ids.len()].join(",");
        let sql = format!(
            "SELECT account_id, account_label, replace(substr(yyyy_mm_dd, 1, 7), '_', '-') AS month, SUM(amount) AS monthly_sum
             FROM transactions
             WHERE account_id IN ({placeholders})
             GROUP BY account_id, month
             ORDER BY account_id, month"
        );
        let args: Vec<SqlValue> = account_ids
            .iter()
            .map(|&id| SqlValue::Integer(id))
            .collect();
        let mut stmt = conn.prepare(&sql)?;
        let raw_rows: Vec<(i64, String, String, i64)> = stmt
            .query_map(params_from_iter(args.iter()), |row| {
                Ok((
                    row.get("account_id")?,
                    row.get::<_, Option<String>>("account_label")?
                        .unwrap_or_default(),
                    row.get("month")?,
                    row.get("monthly_sum")?,
                ))
            })?
            .collect::<Result<Vec<_>, _>>()?;

        let mut cumulative: HashMap<i64, i64> = HashMap::new();
        let mut result = Vec::with_capacity(raw_rows.len());
        for (aid, label, month, monthly_sum) in raw_rows {
            let entry = cumulative.entry(aid).or_insert(0);
            *entry += monthly_sum;
            result.push(AccountMonthBalance {
                account_id: aid,
                account_label: label,
                month,
                balance: *entry,
            });
        }
        Ok(result)
    }

    pub fn balances_by_account(
        conn: &Connection,
        account_ids: &[i64],
    ) -> Result<HashMap<i64, i64>, AppError> {
        if account_ids.is_empty() {
            return Ok(HashMap::new());
        }
        let placeholders = vec!["?"; account_ids.len()].join(",");
        let sql = format!(
            "SELECT account_id, COALESCE(SUM(amount), 0) AS balance
             FROM transactions
             WHERE account_id IN ({placeholders})
             GROUP BY account_id"
        );
        let args: Vec<SqlValue> = account_ids
            .iter()
            .map(|&id| SqlValue::Integer(id))
            .collect();
        let mut stmt = conn.prepare(&sql)?;
        let rows: Vec<(i64, i64)> = stmt
            .query_map(params_from_iter(args.iter()), |row| {
                Ok((row.get("account_id")?, row.get("balance")?))
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows.into_iter().collect())
    }

    pub fn sync_account_label(
        conn: &Connection,
        account_id: i64,
        label: &str,
    ) -> Result<(), AppError> {
        conn.execute(
            "UPDATE transactions SET account_label = ?1, updated_at = datetime('now') WHERE account_id = ?2",
            params![label, account_id],
        )?;
        Ok(())
    }

    pub fn sync_category_label(
        conn: &Connection,
        category_id: i64,
        label: &str,
    ) -> Result<(), AppError> {
        conn.execute(
            "UPDATE transactions SET category_label = ?1, updated_at = datetime('now') WHERE category_id = ?2",
            params![label, category_id],
        )?;
        Ok(())
    }

    pub fn clear_category(conn: &Connection, category_id: i64) -> Result<(), AppError> {
        conn.execute(
            "UPDATE transactions SET category_id = NULL, category_label = '', updated_at = datetime('now') WHERE category_id = ?1",
            [category_id],
        )?;
        Ok(())
    }
}
