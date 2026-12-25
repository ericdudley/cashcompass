use std::collections::{HashMap, HashSet};

use jiff::civil::{Date, DateTime};
use jiff::Timestamp;
use rusqlite::{params, Connection};
use serde_json::{json, Map, Value};

use crate::modules::finance::repository::account::AccountRepository;
use crate::modules::finance::repository::annual_income::AnnualIncomeRepository;
use crate::modules::finance::repository::budget::BudgetRepository;
use crate::modules::finance::repository::category::CategoryRepository;
use crate::modules::finance::repository::transaction::TransactionRepository;
use crate::modules::finance::services::budget::month_bounds;
use crate::platform::error::AppError;

pub const SUPPORTED_FORMAT: &str = "cashcompass.backup";
pub const SUPPORTED_VERSION: i64 = 5;

fn now_utc_iso() -> String {
    Timestamp::now().strftime("%Y-%m-%dT%H:%M:%SZ").to_string()
}

fn now_utc_sqlite() -> String {
    Timestamp::now().strftime("%Y-%m-%d %H:%M:%S").to_string()
}

fn format_timestamp(value: &str) -> String {
    let raw = value.trim();
    if raw.is_empty() {
        return String::new();
    }
    if raw.ends_with('Z')
        || (raw.contains('T')
            && raw
                .get(10..)
                .is_some_and(|tail| tail.contains('+') || tail.contains('-')))
    {
        return raw.to_string();
    }
    if let Ok(dt) = DateTime::strptime("%Y-%m-%d %H:%M:%S", raw) {
        return format!("{}Z", dt.strftime("%Y-%m-%dT%H:%M:%S"));
    }
    if let Ok(dt) = DateTime::strptime("%Y-%m-%dT%H:%M:%S", raw) {
        return format!("{}Z", dt.strftime("%Y-%m-%dT%H:%M:%S"));
    }
    raw.to_string()
}

fn parse_timestamp(value: Option<&Value>, field_name: &str) -> Result<String, AppError> {
    let raw = match value {
        None | Some(Value::Null) => return Ok(now_utc_sqlite()),
        Some(Value::String(s)) => s.trim(),
        Some(other) => {
            return Err(AppError::Validation(format!(
                "invalid {field_name}: {other}"
            )))
        }
    };
    if raw.is_empty() {
        return Ok(now_utc_sqlite());
    }
    if let Ok(dt) = DateTime::strptime("%Y-%m-%d %H:%M:%S", raw) {
        return Ok(dt.strftime("%Y-%m-%d %H:%M:%S").to_string());
    }
    if let Ok(ts) = raw.parse::<Timestamp>() {
        return Ok(ts.strftime("%Y-%m-%d %H:%M:%S").to_string());
    }
    if let Ok(dt) = raw.parse::<DateTime>() {
        return Ok(dt.strftime("%Y-%m-%d %H:%M:%S").to_string());
    }
    Err(AppError::Validation(format!(
        "invalid {field_name}: '{raw}'"
    )))
}

fn parse_occurred_at(value: Option<&Value>, field_name: &str) -> Result<String, AppError> {
    let Some(Value::String(s)) = value else {
        return Err(AppError::Validation(format!("invalid {field_name}")));
    };
    let raw = s.trim();
    if raw.len() == 10 {
        if let Ok(d) = raw.parse::<Date>() {
            return Ok(d.to_string());
        }
    }
    if let Some(prefix) = raw.get(..10) {
        // Validate that the full string is a valid ISO timestamp or datetime, then retain calendar date
        let valid_ts = raw.parse::<Timestamp>().is_ok()
            || raw.parse::<DateTime>().is_ok()
            || raw.parse::<jiff::Zoned>().is_ok();
        if valid_ts {
            if let Ok(d) = prefix.parse::<Date>() {
                return Ok(d.to_string());
            }
        }
    }
    Err(AppError::Validation(format!(
        "invalid {field_name}: '{raw}'"
    )))
}

fn require_bool(val: Option<&Value>, field_name: &str) -> Result<bool, AppError> {
    val.and_then(Value::as_bool)
        .ok_or_else(|| AppError::Validation(format!("{field_name} must be a boolean")))
}

fn require_int(val: Option<&Value>, field_name: &str) -> Result<i64, AppError> {
    val.and_then(Value::as_i64)
        .ok_or_else(|| AppError::Validation(format!("{field_name} must be an integer")))
}

fn require_str(val: Option<&Value>, field_name: &str) -> Result<String, AppError> {
    let s = val
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| AppError::Validation(format!("{field_name} must be a non-empty string")))?;
    Ok(s.to_string())
}

fn csv_escape(field: &str) -> String {
    if field.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", field.replace('"', "\"\""))
    } else {
        field.to_string()
    }
}

pub struct BackupService;

impl BackupService {
    pub fn export_backup(conn: &Connection) -> Result<Value, AppError> {
        let mut accounts = AccountRepository::list(conn)?;
        accounts.sort_by_key(|a| a.id);

        let mut categories = CategoryRepository::list(conn)?;
        categories.sort_by_key(|c| c.id);

        let mut transactions = TransactionRepository::list_all(conn)?;
        transactions.sort_by_key(|t| t.id);

        let mut annual_incomes = AnnualIncomeRepository::list(conn)?;
        annual_incomes.sort_by_key(|i| i.tax_year);

        let category_uids: HashMap<i64, &str> =
            categories.iter().map(|c| (c.id, c.uid.as_str())).collect();

        let budget_plans: Vec<Value> = BudgetRepository::list_plans(conn)?
            .into_iter()
            .map(|p| {
                json!({
                    "year": p.year,
                    "category_id": p.category_id.and_then(|id| category_uids.get(&id).copied()),
                    "period": p.period,
                    "annual_amount_cents": p.annual_amount_cents,
                })
            })
            .collect();

        let rollover: Vec<Value> = BudgetRepository::list_rollover(conn)?
            .into_iter()
            .map(|c| {
                json!({
                    "month": c.month,
                    "category_id": c.category_id.and_then(|id| category_uids.get(&id).copied()),
                    "enabled": c.enabled,
                })
            })
            .collect();

        let monthly_budgets: Vec<Value> = BudgetRepository::list(conn, "")?
            .into_iter()
            .map(|b| {
                json!({
                    "month": b.month,
                    "category_id": b.category_id.and_then(|id| category_uids.get(&id).copied()),
                    "amount_cents": b.amount_cents,
                })
            })
            .collect();

        let acct_json: Vec<Value> = accounts
            .iter()
            .map(|a| {
                json!({
                    "id": a.uid,
                    "legacy_numeric_id": a.id,
                    "label": a.label,
                    "account_type": a.account_type,
                    "is_archived": a.is_archived,
                    "created_at": format_timestamp(&a.created_at),
                    "updated_at": format_timestamp(&a.updated_at),
                })
            })
            .collect();

        let cat_json: Vec<Value> = categories
            .iter()
            .map(|c| {
                json!({
                    "id": c.uid,
                    "legacy_numeric_id": c.id,
                    "label": c.label,
                    "created_at": format_timestamp(&c.created_at),
                    "updated_at": format_timestamp(&c.updated_at),
                })
            })
            .collect();

        let txn_json: Vec<Value> = transactions
            .iter()
            .map(|t| {
                let occurred = if !t.iso8601.is_empty() {
                    t.iso8601.clone()
                } else {
                    t.date.replace('_', "-")
                };
                json!({
                    "id": t.uid,
                    "legacy_numeric_id": t.id,
                    "occurred_at": occurred,
                    "amount_cents": t.amount,
                    "label": t.label,
                    "account_id": t.account_uid,
                    "category_id": t.category_uid,
                    "created_at": format_timestamp(&t.created_at),
                    "updated_at": format_timestamp(&t.updated_at),
                })
            })
            .collect();

        let inc_json: Vec<Value> = annual_incomes
            .iter()
            .map(|i| {
                json!({
                    "id": i.uid,
                    "legacy_numeric_id": i.id,
                    "tax_year": i.tax_year,
                    "gross_income_cents": i.gross_income_cents,
                    "federal_tax_cents": i.federal_tax_cents,
                    "state_tax_cents": i.state_tax_cents,
                    "notes": i.notes,
                    "created_at": format_timestamp(&i.created_at),
                    "updated_at": format_timestamp(&i.updated_at),
                })
            })
            .collect();

        Ok(json!({
            "format": SUPPORTED_FORMAT,
            "version": SUPPORTED_VERSION,
            "exported_at": now_utc_iso(),
            "app": { "name": "CashCompass" },
            "schema": {
                "entities": [
                    "accounts",
                    "categories",
                    "transactions",
                    "annual_incomes",
                    "monthly_budgets",
                    "budget_plans",
                    "monthly_budget_rollover"
                ]
            },
            "budget_plans": budget_plans,
            "monthly_budget_rollover": rollover,
            "monthly_budgets": monthly_budgets,
            "accounts": acct_json,
            "categories": cat_json,
            "transactions": txn_json,
            "annual_incomes": inc_json,
        }))
    }

    pub fn export_backup_json(conn: &Connection) -> Result<String, AppError> {
        let val = Self::export_backup(conn)?;
        let mut s = serde_json::to_string_pretty(&val)
            .map_err(|e| AppError::Internal(format!("json encode failed: {e}")))?;
        s.push('\n');
        Ok(s)
    }

    pub fn export_transactions_csv(conn: &Connection) -> Result<String, AppError> {
        let accounts: HashMap<i64, _> = AccountRepository::list(conn)?
            .into_iter()
            .map(|a| (a.id, a))
            .collect();
        let mut transactions = TransactionRepository::list_all(conn)?;
        transactions.sort_by(|a, b| b.date.cmp(&a.date).then_with(|| b.id.cmp(&a.id)));

        let mut out = String::from(
            "transaction_id,date,amount_cents,amount,label,account,account_type,category,archived_account\r\n",
        );
        for txn in transactions {
            let acct = txn.account_id.and_then(|id| accounts.get(&id));
            let date = if !txn.iso8601.is_empty() {
                txn.iso8601.as_str()
            } else {
                ""
            };
            let date_fallback;
            let date_str = if !date.is_empty() {
                date
            } else {
                date_fallback = txn.date.replace('_', "-");
                &date_fallback
            };
            let amt_dollars = format!("{:.2}", (txn.amount as f64) / 100.0);
            let acct_type = acct.map(|a| a.account_type.as_str()).unwrap_or("");
            let archived = if acct.is_some_and(|a| a.is_archived) {
                "true"
            } else {
                "false"
            };
            let cols = [
                csv_escape(&txn.uid),
                csv_escape(date_str),
                txn.amount.to_string(),
                amt_dollars,
                csv_escape(&txn.label),
                csv_escape(&txn.account_label),
                csv_escape(acct_type),
                csv_escape(&txn.category_label),
                archived.to_string(),
            ];
            out.push_str(&cols.join(","));
            out.push_str("\r\n");
        }
        Ok(out)
    }

    pub fn parse_backup_upload(content: &[u8]) -> Result<Map<String, Value>, AppError> {
        let val: Value = serde_json::from_slice(content)
            .map_err(|_| AppError::Validation("invalid backup JSON".to_string()))?;
        let obj = val.as_object().cloned().ok_or_else(|| {
            AppError::Validation("backup payload must be a JSON object".to_string())
        })?;
        Self::validate_backup(&obj)?;
        Ok(obj)
    }

    pub fn restore_backup(
        conn: &mut Connection,
        payload: &Map<String, Value>,
    ) -> Result<(), AppError> {
        Self::validate_backup(payload)?;
        let version = payload["version"].as_i64().unwrap();

        let accounts = payload["accounts"].as_array().unwrap();
        let categories = payload["categories"].as_array().unwrap();
        let transactions = payload["transactions"].as_array().unwrap();
        let annual_incomes = payload
            .get("annual_incomes")
            .and_then(Value::as_array)
            .map(Vec::as_slice)
            .unwrap_or(&[]);
        let monthly_budgets = if version >= 3 {
            payload
                .get("monthly_budgets")
                .and_then(Value::as_array)
                .map(Vec::as_slice)
                .unwrap_or(&[])
        } else {
            &[]
        };

        let mut account_rows = Vec::with_capacity(accounts.len());
        let mut account_uid_to_id: HashMap<String, i64> = HashMap::new();
        let mut account_uid_to_label: HashMap<String, String> = HashMap::new();
        for acct in accounts {
            let label = require_str(acct.get("label"), "account label")?;
            let account_type = require_str(acct.get("account_type"), "account_type")?;
            if account_type != "expenses" && account_type != "net_worth" {
                return Err(AppError::Validation(format!(
                    "unsupported account_type: {account_type}"
                )));
            }
            let uid = require_str(acct.get("id"), "account id")?;
            let legacy_id =
                require_int(acct.get("legacy_numeric_id"), "account legacy_numeric_id")?;
            let is_archived = require_bool(acct.get("is_archived"), "account is_archived")?;
            let created_at = parse_timestamp(acct.get("created_at"), "account created_at")?;
            let updated_at = parse_timestamp(acct.get("updated_at"), "account updated_at")?;
            account_uid_to_id.insert(uid.clone(), legacy_id);
            account_uid_to_label.insert(uid.clone(), label.clone());
            account_rows.push((
                legacy_id,
                uid,
                label,
                account_type,
                if is_archived { 1i64 } else { 0i64 },
                created_at,
                updated_at,
            ));
        }

        let mut category_rows = Vec::with_capacity(categories.len());
        let mut category_uid_to_id: HashMap<String, i64> = HashMap::new();
        let mut category_uid_to_label: HashMap<String, String> = HashMap::new();
        for cat in categories {
            let uid = require_str(cat.get("id"), "category id")?;
            let legacy_id =
                require_int(cat.get("legacy_numeric_id"), "category legacy_numeric_id")?;
            let label = require_str(cat.get("label"), "category label")?;
            let created_at = parse_timestamp(cat.get("created_at"), "category created_at")?;
            let updated_at = parse_timestamp(cat.get("updated_at"), "category updated_at")?;
            category_uid_to_id.insert(uid.clone(), legacy_id);
            category_uid_to_label.insert(uid.clone(), label.clone());
            category_rows.push((legacy_id, uid, label, created_at, updated_at));
        }

        let mut transaction_rows = Vec::with_capacity(transactions.len());
        for txn in transactions {
            let uid = require_str(txn.get("id"), "transaction id")?;
            let legacy_id = require_int(
                txn.get("legacy_numeric_id"),
                "transaction legacy_numeric_id",
            )?;
            let occurred_at = parse_occurred_at(txn.get("occurred_at"), "occurred_at")?;
            let amount = require_int(txn.get("amount_cents"), "amount_cents")?;
            if amount == 0 {
                return Err(AppError::Validation(
                    "amount_cents must be non-zero".to_string(),
                ));
            }
            let label = require_str(txn.get("label"), "transaction label")?;

            let account_uid = match txn.get("account_id") {
                None | Some(Value::Null) => None,
                v => Some(require_str(v, "transaction account_id")?),
            };
            let category_uid = match txn.get("category_id") {
                None | Some(Value::Null) => None,
                v => Some(require_str(v, "transaction category_id")?),
            };

            let (acct_id, acct_label) = match &account_uid {
                Some(auid) => {
                    let Some(&aid) = account_uid_to_id.get(auid) else {
                        return Err(AppError::Validation(format!(
                            "transaction account_id does not resolve: {auid}"
                        )));
                    };
                    (Some(aid), account_uid_to_label[auid].clone())
                }
                None => (None, String::new()),
            };

            let (cat_id, cat_label) = match &category_uid {
                Some(cuid) => {
                    let Some(&cid) = category_uid_to_id.get(cuid) else {
                        return Err(AppError::Validation(format!(
                            "transaction category_id does not resolve: {cuid}"
                        )));
                    };
                    (Some(cid), category_uid_to_label[cuid].clone())
                }
                None => (None, String::new()),
            };

            let created_at = parse_timestamp(txn.get("created_at"), "transaction created_at")?;
            let updated_at = parse_timestamp(txn.get("updated_at"), "transaction updated_at")?;
            let ymd = occurred_at.replace('-', "_");
            transaction_rows.push((
                legacy_id,
                uid,
                occurred_at,
                ymd,
                amount,
                label,
                acct_id,
                acct_label,
                cat_id,
                cat_label,
                created_at,
                updated_at,
            ));
        }

        let mut annual_income_rows = Vec::with_capacity(annual_incomes.len());
        let mut seen_years = HashSet::new();
        for inc in annual_incomes {
            let uid = require_str(inc.get("id"), "annual income id")?;
            let legacy_id = require_int(
                inc.get("legacy_numeric_id"),
                "annual income legacy_numeric_id",
            )?;
            let tax_year = require_int(inc.get("tax_year"), "annual income tax_year")?;
            let gross = require_int(
                inc.get("gross_income_cents"),
                "annual income gross_income_cents",
            )?;
            let fed = require_int(
                inc.get("federal_tax_cents"),
                "annual income federal_tax_cents",
            )?;
            let state = require_int(inc.get("state_tax_cents"), "annual income state_tax_cents")?;
            let notes = match inc.get("notes") {
                None => String::new(),
                Some(Value::String(s)) => s.trim().to_string(),
                _ => {
                    return Err(AppError::Validation(
                        "annual income notes must be a string".to_string(),
                    ))
                }
            };
            if !(1900..=9999).contains(&tax_year) {
                return Err(AppError::Validation(
                    "annual income tax_year must be between 1900 and 9999".to_string(),
                ));
            }
            if !seen_years.insert(tax_year) {
                return Err(AppError::Validation(format!(
                    "duplicate annual income tax_year: {tax_year}"
                )));
            }
            if gross <= 0 {
                return Err(AppError::Validation(
                    "annual income gross_income_cents must be greater than zero".to_string(),
                ));
            }
            if fed < 0 || state < 0 {
                return Err(AppError::Validation(
                    "annual income tax amounts cannot be negative".to_string(),
                ));
            }
            if i128::from(fed) + i128::from(state) > i128::from(gross) {
                return Err(AppError::Validation(
                    "annual income taxes cannot exceed gross income".to_string(),
                ));
            }
            let created_at = parse_timestamp(inc.get("created_at"), "annual income created_at")?;
            let updated_at = parse_timestamp(inc.get("updated_at"), "annual income updated_at")?;
            annual_income_rows.push((
                legacy_id, uid, tax_year, gross, fed, state, notes, created_at, updated_at,
            ));
        }

        let mut budget_rows: Vec<(String, Option<i64>, Option<i64>)> = Vec::new();
        let mut budget_keys: HashSet<(String, Option<String>)> = HashSet::new();
        for b in monthly_budgets {
            let Some(b_obj) = b.as_object() else {
                return Err(AppError::Validation(
                    "monthly budget must be an object".to_string(),
                ));
            };
            let month = require_str(b_obj.get("month"), "budget month")?;
            month_bounds(&month)?;
            let Some(raw_amt) = b_obj.get("amount_cents") else {
                return Err(AppError::Validation(
                    "budget amount_cents is required".to_string(),
                ));
            };
            let amount = if raw_amt.is_null() && version >= 4 {
                None
            } else {
                let v = require_int(Some(raw_amt), "budget amount_cents")?;
                if v < 0 {
                    return Err(AppError::Validation(
                        "budget amount_cents must be a non-negative SQLite integer".to_string(),
                    ));
                }
                Some(v)
            };
            let cat_uid = match b_obj.get("category_id") {
                None | Some(Value::Null) => None,
                v => {
                    let s = require_str(v, "budget category_id")?;
                    if !category_uid_to_id.contains_key(&s) {
                        return Err(AppError::Validation(format!(
                            "budget category_id does not resolve: {s}"
                        )));
                    }
                    Some(s)
                }
            };
            if !budget_keys.insert((month.clone(), cat_uid.clone())) {
                return Err(AppError::Validation(
                    "duplicate monthly budget category".to_string(),
                ));
            }
            let cid = cat_uid.as_ref().map(|u| category_uid_to_id[u]);
            budget_rows.push((month, cid, amount));
        }

        let resolve_budget_cat = |obj: &Map<String, Value>| -> Result<Option<i64>, AppError> {
            match obj.get("category_id") {
                None | Some(Value::Null) => Ok(None),
                v => {
                    let s = require_str(v, "budget category_id")?;
                    category_uid_to_id
                        .get(&s)
                        .copied()
                        .map(Some)
                        .ok_or_else(|| {
                            AppError::Validation("budget category_id does not resolve".to_string())
                        })
                }
            }
        };

        let mut plan_rows: Vec<(i64, Option<i64>, String, Option<i64>)> = Vec::new();
        let mut rollover_rows: Vec<(String, Option<i64>, i64)> = Vec::new();
        if version >= 5 {
            let mut plan_keys = HashSet::new();
            for p in payload["budget_plans"].as_array().unwrap() {
                let Some(p_obj) = p.as_object() else {
                    return Err(AppError::Validation(
                        "budget plan must be an object".to_string(),
                    ));
                };
                let year = require_int(p_obj.get("year"), "budget plan year")?;
                let period = p_obj.get("period").and_then(Value::as_str).unwrap_or("");
                if !(1..=9999).contains(&year) || (period != "monthly" && period != "annual") {
                    return Err(AppError::Validation(
                        "invalid budget plan year or period".to_string(),
                    ));
                }
                let Some(raw_amt) = p_obj.get("annual_amount_cents") else {
                    return Err(AppError::Validation(
                        "annual_amount_cents is required".to_string(),
                    ));
                };
                let amount = if raw_amt.is_null() {
                    None
                } else {
                    let v = require_int(Some(raw_amt), "annual_amount_cents")?;
                    if v < 0 || period != "annual" {
                        return Err(AppError::Validation(
                            "invalid annual budget amount".to_string(),
                        ));
                    }
                    Some(v)
                };
                let cid = resolve_budget_cat(p_obj)?;
                if !plan_keys.insert((year, cid)) {
                    return Err(AppError::Validation("duplicate budget plan".to_string()));
                }
                plan_rows.push((year, cid, period.to_string(), amount));
            }

            let mut rollover_keys = HashSet::new();
            for r in payload["monthly_budget_rollover"].as_array().unwrap() {
                let Some(r_obj) = r.as_object() else {
                    return Err(AppError::Validation(
                        "rollover change must be an object".to_string(),
                    ));
                };
                let month = require_str(r_obj.get("month"), "rollover month")?;
                month_bounds(&month)?;
                let cid = resolve_budget_cat(r_obj)?;
                let enabled = require_bool(r_obj.get("enabled"), "rollover enabled")?;
                if !rollover_keys.insert((month.clone(), cid)) {
                    return Err(AppError::Validation(
                        "duplicate rollover change".to_string(),
                    ));
                }
                rollover_rows.push((month, cid, if enabled { 1 } else { 0 }));
            }
        } else {
            let mut earliest: HashMap<Option<i64>, String> = HashMap::new();
            for (month, cid, _) in &budget_rows {
                earliest
                    .entry(*cid)
                    .and_modify(|e| {
                        if month < e {
                            *e = month.clone();
                        }
                    })
                    .or_insert_with(|| month.clone());
            }
            for (cid, month) in earliest {
                let y: i64 = month[..4].parse().unwrap_or(2026);
                plan_rows.push((y, cid, "monthly".to_string(), None));
                rollover_rows.push((month, cid, 1));
            }
        }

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

        for (id, uid, label, atype, archived, created, updated) in account_rows {
            tx.execute(
                "INSERT INTO accounts (id, uid, label, account_type, is_archived, created_at, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![id, uid, label, atype, archived, created, updated],
            )?;
        }
        for (id, uid, label, created, updated) in category_rows {
            tx.execute(
                "INSERT INTO categories (id, uid, label, created_at, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![id, uid, label, created, updated],
            )?;
        }
        for (month, cid, amt) in budget_rows {
            tx.execute(
                "INSERT INTO monthly_budgets (month, category_id, amount_cents) VALUES (?1, ?2, ?3)",
                params![month, cid, amt],
            )?;
        }
        for (year, cid, period, amt) in plan_rows {
            tx.execute(
                "INSERT INTO budget_plans (year, category_id, period, annual_amount_cents) VALUES (?1, ?2, ?3, ?4)",
                params![year, cid, period, amt],
            )?;
        }
        for (month, cid, enabled) in rollover_rows {
            tx.execute(
                "INSERT INTO monthly_budget_rollover (month, category_id, enabled) VALUES (?1, ?2, ?3)",
                params![month, cid, enabled],
            )?;
        }
        for (id, uid, iso, ymd, amt, label, aid, alabel, cid, clabel, created, updated) in
            transaction_rows
        {
            tx.execute(
                "INSERT INTO transactions (
                    id, uid, iso8601, yyyy_mm_dd, amount, label,
                    account_id, account_label, category_id, category_label,
                    created_at, updated_at
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
                params![id, uid, iso, ymd, amt, label, aid, alabel, cid, clabel, created, updated],
            )?;
        }
        for (id, uid, year, gross, fed, state, notes, created, updated) in annual_income_rows {
            tx.execute(
                "INSERT INTO annual_incomes (
                    id, uid, tax_year, gross_income_cents, federal_tax_cents, state_tax_cents,
                    notes, created_at, updated_at
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                params![id, uid, year, gross, fed, state, notes, created, updated],
            )?;
        }

        tx.commit()?;
        Ok(())
    }

    fn validate_backup(payload: &Map<String, Value>) -> Result<(), AppError> {
        if payload.get("format").and_then(Value::as_str) != Some(SUPPORTED_FORMAT) {
            return Err(AppError::Validation(
                "unsupported backup format".to_string(),
            ));
        }
        let version = payload
            .get("version")
            .and_then(Value::as_i64)
            .filter(|v| (1..=5).contains(v))
            .ok_or_else(|| AppError::Validation("unsupported backup version".to_string()))?;

        for field in ["accounts", "categories", "transactions"] {
            if !payload.get(field).is_some_and(Value::is_array) {
                return Err(AppError::Validation(format!("{field} must be an array")));
            }
        }
        if version >= 2 && !payload.get("annual_incomes").is_some_and(Value::is_array) {
            return Err(AppError::Validation(
                "annual_incomes must be an array".to_string(),
            ));
        }
        if version >= 3 && !payload.get("monthly_budgets").is_some_and(Value::is_array) {
            return Err(AppError::Validation(
                "monthly_budgets must be an array".to_string(),
            ));
        }
        if version >= 5 {
            for field in ["budget_plans", "monthly_budget_rollover"] {
                if !payload.get(field).is_some_and(Value::is_array) {
                    return Err(AppError::Validation(format!("{field} must be an array")));
                }
            }
        }

        for field in ["accounts", "categories", "transactions"] {
            let arr = payload[field].as_array().unwrap();
            Self::validate_unique_ids(arr, field)?;
            Self::validate_unique_legacy_ids(arr, field)?;
        }
        if version >= 2 {
            let arr = payload["annual_incomes"].as_array().unwrap();
            Self::validate_unique_ids(arr, "annual_incomes")?;
            Self::validate_unique_legacy_ids(arr, "annual_incomes")?;
        }
        Ok(())
    }

    fn validate_unique_ids(records: &[Value], field_name: &str) -> Result<(), AppError> {
        let mut seen = HashSet::new();
        for (idx, rec) in records.iter().enumerate() {
            let Some(obj) = rec.as_object() else {
                return Err(AppError::Validation(format!(
                    "{field_name}[{idx}] must be an object"
                )));
            };
            let Some(id) = obj
                .get("id")
                .and_then(Value::as_str)
                .filter(|s| !s.trim().is_empty())
            else {
                return Err(AppError::Validation(format!(
                    "{field_name}[{idx}].id must be a non-empty string"
                )));
            };
            if !seen.insert(id.to_string()) {
                return Err(AppError::Validation(format!(
                    "duplicate {field_name} id: {id}"
                )));
            }
        }
        Ok(())
    }

    fn validate_unique_legacy_ids(records: &[Value], field_name: &str) -> Result<(), AppError> {
        let mut seen = HashSet::new();
        for (idx, rec) in records.iter().enumerate() {
            let Some(legacy_id) = rec.get("legacy_numeric_id").and_then(Value::as_i64) else {
                return Err(AppError::Validation(format!(
                    "{field_name}[{idx}].legacy_numeric_id must be an integer"
                )));
            };
            if !seen.insert(legacy_id) {
                return Err(AppError::Validation(format!(
                    "duplicate {field_name} legacy_numeric_id: {legacy_id}"
                )));
            }
        }
        Ok(())
    }
}
