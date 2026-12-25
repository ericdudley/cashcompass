use jiff::civil::Date;
use rusqlite::{params, Connection};

use crate::platform::dates::local_today;
use crate::platform::error::AppError;
use crate::platform::ids::generate_uid;

pub fn seed_if_empty(conn: &mut Connection) -> Result<bool, AppError> {
    let count: i64 = conn.query_row("SELECT COUNT(1) FROM accounts", [], |row| row.get(0))?;
    if count > 0 {
        return Ok(false);
    }

    let tx = conn.transaction()?;

    tx.execute(
        "INSERT INTO accounts (uid, label, account_type) VALUES (?1, 'Checking', 'net_worth')",
        [generate_uid("acct")],
    )?;
    tx.execute(
        "INSERT INTO accounts (uid, label, account_type) VALUES (?1, 'Savings', 'net_worth')",
        [generate_uid("acct")],
    )?;
    tx.execute(
        "INSERT INTO accounts (uid, label, account_type) VALUES (?1, 'Daily Expenses', 'expenses')",
        [generate_uid("acct")],
    )?;

    tx.execute(
        "INSERT INTO categories (uid, label) VALUES (?1, 'Groceries')",
        [generate_uid("cat")],
    )?;
    tx.execute(
        "INSERT INTO categories (uid, label) VALUES (?1, 'Utilities')",
        [generate_uid("cat")],
    )?;
    tx.execute(
        "INSERT INTO categories (uid, label) VALUES (?1, 'Transport')",
        [generate_uid("cat")],
    )?;

    let daily_id: i64 = tx.query_row(
        "SELECT id FROM accounts WHERE label = 'Daily Expenses'",
        [],
        |row| row.get(0),
    )?;
    let groc_id: i64 = tx.query_row(
        "SELECT id FROM categories WHERE label = 'Groceries'",
        [],
        |row| row.get(0),
    )?;
    let util_id: i64 = tx.query_row(
        "SELECT id FROM categories WHERE label = 'Utilities'",
        [],
        |row| row.get(0),
    )?;
    let trans_id: i64 = tx.query_row(
        "SELECT id FROM categories WHERE label = 'Transport'",
        [],
        |row| row.get(0),
    )?;

    let now = local_today();
    let (year, month) = (now.year(), now.month());

    let fmt_pair = |day: i8| {
        let dt = Date::new(year, month, day).unwrap();
        (
            dt.strftime("%Y-%m-%d").to_string(),
            dt.strftime("%Y_%m_%d").to_string(),
        )
    };

    let (d1_iso, d1_ymd) = fmt_pair(1);
    let (d2_iso, d2_ymd) = fmt_pair(2);
    let (d3_iso, d3_ymd) = fmt_pair(3);

    tx.execute(
        "INSERT INTO transactions (
            uid, iso8601, yyyy_mm_dd, amount, label, account_id, account_label, category_id, category_label
        ) VALUES (?1, ?2, ?3, -5432, 'Weekly shop', ?4, 'Daily Expenses', ?5, 'Groceries')",
        params![generate_uid("txn"), d1_iso, d1_ymd, daily_id, groc_id],
    )?;
    tx.execute(
        "INSERT INTO transactions (
            uid, iso8601, yyyy_mm_dd, amount, label, account_id, account_label, category_id, category_label
        ) VALUES (?1, ?2, ?3, -9800, 'Electric bill', ?4, 'Daily Expenses', ?5, 'Utilities')",
        params![generate_uid("txn"), d2_iso, d2_ymd, daily_id, util_id],
    )?;
    tx.execute(
        "INSERT INTO transactions (
            uid, iso8601, yyyy_mm_dd, amount, label, account_id, account_label, category_id, category_label
        ) VALUES (?1, ?2, ?3, -3200, 'Bus pass', ?4, 'Daily Expenses', ?5, 'Transport')",
        params![generate_uid("txn"), d3_iso, d3_ymd, daily_id, trans_id],
    )?;

    tx.commit()?;
    Ok(true)
}

pub fn reset_finance_tables(conn: &mut Connection) -> Result<(), AppError> {
    let tx = conn.transaction()?;
    tx.execute("DELETE FROM budget_plans", [])?;
    tx.execute("DELETE FROM monthly_budget_rollover", [])?;
    tx.execute("DELETE FROM monthly_budgets", [])?;
    tx.execute("DELETE FROM annual_incomes", [])?;
    tx.execute("DELETE FROM transactions", [])?;
    tx.execute("DELETE FROM categories", [])?;
    tx.execute("DELETE FROM accounts", [])?;
    tx.execute(
        "DELETE FROM sqlite_sequence WHERE name IN ('annual_incomes','transactions','categories','accounts')",
        [],
    )?;
    tx.commit()?;
    seed_if_empty(conn)?;
    Ok(())
}
