use rusqlite::Connection;

use crate::modules::finance::models::AnnualIncome;
use crate::modules::finance::repository::annual_income::AnnualIncomeRepository;
use crate::platform::error::AppError;

pub struct AnnualIncomeService;

impl AnnualIncomeService {
    fn validate(
        tax_year: i64,
        gross_income_cents: i64,
        federal_tax_cents: i64,
        state_tax_cents: i64,
        notes: &str,
    ) -> Result<String, AppError> {
        if !(1900..=9999).contains(&tax_year) {
            return Err(AppError::Validation(
                "tax year must be between 1900 and 9999".to_string(),
            ));
        }
        if gross_income_cents <= 0 {
            return Err(AppError::Validation(
                "gross income must be greater than zero".to_string(),
            ));
        }
        if federal_tax_cents < 0 || state_tax_cents < 0 {
            return Err(AppError::Validation(
                "tax amounts cannot be negative".to_string(),
            ));
        }
        if i128::from(federal_tax_cents) + i128::from(state_tax_cents)
            > i128::from(gross_income_cents)
        {
            return Err(AppError::Validation(
                "federal and state tax cannot exceed gross income".to_string(),
            ));
        }
        Ok(notes.trim().to_string())
    }

    pub fn list(conn: &Connection) -> Result<Vec<AnnualIncome>, AppError> {
        AnnualIncomeRepository::list(conn)
    }

    pub fn get_by_id(conn: &Connection, id: i64) -> Result<AnnualIncome, AppError> {
        AnnualIncomeRepository::get_by_id(conn, id)
    }

    pub fn get_by_year(conn: &Connection, tax_year: i64) -> Result<Option<AnnualIncome>, AppError> {
        AnnualIncomeRepository::get_by_year(conn, tax_year)
    }

    pub fn create(
        conn: &Connection,
        tax_year: i64,
        gross_income_cents: i64,
        federal_tax_cents: i64,
        state_tax_cents: i64,
        notes: &str,
    ) -> Result<AnnualIncome, AppError> {
        let notes = Self::validate(
            tax_year,
            gross_income_cents,
            federal_tax_cents,
            state_tax_cents,
            notes,
        )?;
        if AnnualIncomeRepository::get_by_year(conn, tax_year)?.is_some() {
            return Err(AppError::Validation(format!(
                "annual income for {tax_year} already exists"
            )));
        }
        AnnualIncomeRepository::create(
            conn,
            tax_year,
            gross_income_cents,
            federal_tax_cents,
            state_tax_cents,
            &notes,
        )
    }

    pub fn update(
        conn: &Connection,
        id: i64,
        tax_year: i64,
        gross_income_cents: i64,
        federal_tax_cents: i64,
        state_tax_cents: i64,
        notes: &str,
    ) -> Result<AnnualIncome, AppError> {
        let notes = Self::validate(
            tax_year,
            gross_income_cents,
            federal_tax_cents,
            state_tax_cents,
            notes,
        )?;
        AnnualIncomeRepository::get_by_id(conn, id)?;
        if let Some(existing) = AnnualIncomeRepository::get_by_year(conn, tax_year)? {
            if existing.id != id {
                return Err(AppError::Validation(format!(
                    "annual income for {tax_year} already exists"
                )));
            }
        }
        AnnualIncomeRepository::update(
            conn,
            id,
            tax_year,
            gross_income_cents,
            federal_tax_cents,
            state_tax_cents,
            &notes,
        )?;
        AnnualIncomeRepository::get_by_id(conn, id)
    }

    pub fn delete(conn: &Connection, id: i64) -> Result<(), AppError> {
        AnnualIncomeRepository::get_by_id(conn, id)?;
        AnnualIncomeRepository::delete(conn, id)
    }
}
