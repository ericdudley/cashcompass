use rusqlite::{params, Connection};

use crate::modules::finance::models::{BudgetPlan, MonthlyBudget, MonthlyRolloverChange};
use crate::platform::error::AppError;

pub struct BudgetRepository;

impl BudgetRepository {
    pub fn list(conn: &Connection, month: &str) -> Result<Vec<MonthlyBudget>, AppError> {
        let rows = if month.is_empty() {
            let mut stmt = conn.prepare(
                "SELECT month, category_id, amount_cents
                 FROM monthly_budgets
                 ORDER BY month, COALESCE(category_id, 0)",
            )?;
            let mapped = stmt.query_map([], |row| {
                Ok(MonthlyBudget {
                    month: row.get("month")?,
                    category_id: row.get("category_id")?,
                    amount_cents: row.get("amount_cents")?,
                })
            })?;
            mapped.collect::<Result<Vec<_>, _>>()?
        } else {
            let mut stmt = conn.prepare(
                "SELECT month, category_id, amount_cents
                 FROM monthly_budgets
                 WHERE month = ?1
                 ORDER BY month, COALESCE(category_id, 0)",
            )?;
            let mapped = stmt.query_map([month], |row| {
                Ok(MonthlyBudget {
                    month: row.get("month")?,
                    category_id: row.get("category_id")?,
                    amount_cents: row.get("amount_cents")?,
                })
            })?;
            mapped.collect::<Result<Vec<_>, _>>()?
        };
        Ok(rows)
    }

    pub fn list_plans(conn: &Connection) -> Result<Vec<BudgetPlan>, AppError> {
        let mut stmt = conn.prepare(
            "SELECT year, category_id, period, annual_amount_cents
             FROM budget_plans
             ORDER BY year, COALESCE(category_id, 0)",
        )?;
        let rows = stmt
            .query_map([], |row| {
                Ok(BudgetPlan {
                    year: row.get("year")?,
                    category_id: row.get("category_id")?,
                    period: row.get("period")?,
                    annual_amount_cents: row.get("annual_amount_cents")?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    pub fn list_rollover(conn: &Connection) -> Result<Vec<MonthlyRolloverChange>, AppError> {
        let mut stmt = conn.prepare(
            "SELECT month, category_id, enabled
             FROM monthly_budget_rollover
             ORDER BY month, COALESCE(category_id, 0)",
        )?;
        let rows = stmt
            .query_map([], |row| {
                let enabled: i64 = row.get("enabled")?;
                Ok(MonthlyRolloverChange {
                    month: row.get("month")?,
                    category_id: row.get("category_id")?,
                    enabled: enabled != 0,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    pub fn save_changes(
        conn: &mut Connection,
        limits: &[MonthlyBudget],
        plans: &[BudgetPlan],
        rollover: &[MonthlyRolloverChange],
    ) -> Result<(), AppError> {
        let tx = conn.transaction()?;
        for change in limits {
            tx.execute(
                "DELETE FROM monthly_budgets WHERE month = ?1 AND category_id IS ?2",
                params![change.month, change.category_id],
            )?;
            tx.execute(
                "INSERT INTO monthly_budgets (month, category_id, amount_cents) VALUES (?1, ?2, ?3)",
                params![change.month, change.category_id, change.amount_cents],
            )?;
        }
        for plan in plans {
            tx.execute(
                "DELETE FROM budget_plans WHERE year = ?1 AND category_id IS ?2",
                params![plan.year, plan.category_id],
            )?;
            tx.execute(
                "INSERT INTO budget_plans (year, category_id, period, annual_amount_cents) VALUES (?1, ?2, ?3, ?4)",
                params![plan.year, plan.category_id, plan.period, plan.annual_amount_cents],
            )?;
        }
        for change in rollover {
            tx.execute(
                "DELETE FROM monthly_budget_rollover WHERE month = ?1 AND category_id IS ?2",
                params![change.month, change.category_id],
            )?;
            tx.execute(
                "INSERT INTO monthly_budget_rollover (month, category_id, enabled) VALUES (?1, ?2, ?3)",
                params![change.month, change.category_id, if change.enabled { 1 } else { 0 }],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn clear(conn: &mut Connection) -> Result<(), AppError> {
        let tx = conn.transaction()?;
        tx.execute("DELETE FROM budget_plans", [])?;
        tx.execute("DELETE FROM monthly_budget_rollover", [])?;
        tx.execute("DELETE FROM monthly_budgets", [])?;
        tx.commit()?;
        Ok(())
    }
}
