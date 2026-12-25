use rusqlite::{params, Connection, OptionalExtension, Row};

use crate::modules::finance::models::AnnualIncome;
use crate::platform::error::AppError;
use crate::platform::ids::generate_uid;

const COLS: &str = "id, uid, tax_year, gross_income_cents, federal_tax_cents, state_tax_cents, notes, created_at, updated_at";

fn row_to_annual_income(row: &Row<'_>) -> rusqlite::Result<AnnualIncome> {
    Ok(AnnualIncome {
        id: row.get("id")?,
        uid: row.get("uid")?,
        tax_year: row.get("tax_year")?,
        gross_income_cents: row.get("gross_income_cents")?,
        federal_tax_cents: row.get("federal_tax_cents")?,
        state_tax_cents: row.get("state_tax_cents")?,
        notes: row.get::<_, Option<String>>("notes")?.unwrap_or_default(),
        created_at: row
            .get::<_, Option<String>>("created_at")?
            .unwrap_or_default(),
        updated_at: row
            .get::<_, Option<String>>("updated_at")?
            .unwrap_or_default(),
    })
}

pub struct AnnualIncomeRepository;

impl AnnualIncomeRepository {
    pub fn list(conn: &Connection) -> Result<Vec<AnnualIncome>, AppError> {
        let sql = format!("SELECT {COLS} FROM annual_incomes ORDER BY tax_year DESC");
        let mut stmt = conn.prepare(&sql)?;
        let rows = stmt
            .query_map([], row_to_annual_income)?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    pub fn get_by_id(conn: &Connection, id: i64) -> Result<AnnualIncome, AppError> {
        let sql = format!("SELECT {COLS} FROM annual_incomes WHERE id = ?1");
        conn.query_row(&sql, [id], row_to_annual_income)
            .optional()?
            .ok_or_else(|| AppError::NotFound(format!("annual income {id} not found")))
    }

    pub fn get_by_year(conn: &Connection, tax_year: i64) -> Result<Option<AnnualIncome>, AppError> {
        let sql = format!("SELECT {COLS} FROM annual_incomes WHERE tax_year = ?1");
        let row = conn
            .query_row(&sql, [tax_year], row_to_annual_income)
            .optional()?;
        Ok(row)
    }

    pub fn create(
        conn: &Connection,
        tax_year: i64,
        gross_income_cents: i64,
        federal_tax_cents: i64,
        state_tax_cents: i64,
        notes: &str,
    ) -> Result<AnnualIncome, AppError> {
        conn.execute(
            "INSERT INTO annual_incomes (
                uid, tax_year, gross_income_cents, federal_tax_cents, state_tax_cents, notes
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                generate_uid("inc"),
                tax_year,
                gross_income_cents,
                federal_tax_cents,
                state_tax_cents,
                notes,
            ],
        )?;
        let id = conn.last_insert_rowid();
        Self::get_by_id(conn, id)
    }

    pub fn update(
        conn: &Connection,
        id: i64,
        tax_year: i64,
        gross_income_cents: i64,
        federal_tax_cents: i64,
        state_tax_cents: i64,
        notes: &str,
    ) -> Result<(), AppError> {
        conn.execute(
            "UPDATE annual_incomes
             SET tax_year = ?1,
                 gross_income_cents = ?2,
                 federal_tax_cents = ?3,
                 state_tax_cents = ?4,
                 notes = ?5,
                 updated_at = datetime('now')
             WHERE id = ?6",
            params![
                tax_year,
                gross_income_cents,
                federal_tax_cents,
                state_tax_cents,
                notes,
                id,
            ],
        )?;
        Ok(())
    }

    pub fn delete(conn: &Connection, id: i64) -> Result<(), AppError> {
        conn.execute("DELETE FROM annual_incomes WHERE id = ?1", [id])?;
        Ok(())
    }
}
