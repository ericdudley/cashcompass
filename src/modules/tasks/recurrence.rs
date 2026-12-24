use jiff::civil::Date;
use jiff::ToSpan;

use crate::modules::tasks::models::{TasksError, VALID_RECURRENCE_FREQS};

fn days_in_month(year: i16, month: i8) -> i8 {
    Date::new(year, month, 1)
        .map(|d| d.days_in_month())
        .unwrap_or(28)
}

fn add_months(anchor: Date, months: i64) -> Result<Date, TasksError> {
    let total_months = (i64::from(anchor.year()) * 12 + i64::from(anchor.month() - 1)) + months;
    let year = total_months.div_euclid(12);
    let month = total_months.rem_euclid(12) + 1;
    let year_i16 = i16::try_from(year)
        .map_err(|_| TasksError::Validation("Recurrence date out of range".to_string()))?;
    let month_i8 = month as i8;
    let last_day = days_in_month(year_i16, month_i8);
    let day = anchor.day().min(last_day);
    Date::new(year_i16, month_i8, day)
        .map_err(|e| TasksError::Validation(format!("Invalid recurrence date: {e}")))
}

fn add_years(anchor: Date, years: i64) -> Result<Date, TasksError> {
    let year = i64::from(anchor.year()) + years;
    let year_i16 = i16::try_from(year)
        .map_err(|_| TasksError::Validation("Recurrence date out of range".to_string()))?;
    let month = anchor.month();
    let last_day = days_in_month(year_i16, month);
    let day = anchor.day().min(last_day);
    Date::new(year_i16, month, day)
        .map_err(|e| TasksError::Validation(format!("Invalid recurrence date: {e}")))
}

fn step_from_anchor(
    anchor: Date,
    freq: &str,
    interval: i64,
    steps: i64,
) -> Result<Date, TasksError> {
    let total = interval.saturating_mul(steps);
    match freq {
        "daily" => anchor
            .checked_add(total.days())
            .map_err(|e| TasksError::Validation(format!("Invalid recurrence date: {e}"))),
        "weekly" => anchor
            .checked_add(total.saturating_mul(7).days())
            .map_err(|e| TasksError::Validation(format!("Invalid recurrence date: {e}"))),
        "monthly" => add_months(anchor, total),
        "yearly" => add_years(anchor, total),
        _ => Err(TasksError::Validation(format!(
            "Unsupported recurrence frequency: '{freq}'"
        ))),
    }
}

pub fn next_occurrence_date(
    due_date_str: Option<&str>,
    freq: &str,
    interval: i64,
    today: Date,
) -> Result<String, TasksError> {
    if !VALID_RECURRENCE_FREQS.contains(&freq) {
        return Err(TasksError::Validation(format!(
            "Unsupported recurrence frequency: '{freq}'"
        )));
    }
    if interval < 1 {
        return Err(TasksError::Validation(
            "Recurrence interval must be at least 1".to_string(),
        ));
    }

    let anchor = match due_date_str.and_then(|s| s.get(..10)) {
        Some(prefix) => prefix
            .parse::<Date>()
            .map_err(|_| TasksError::Validation(format!("Invalid due date: '{prefix}'")))?,
        None => today,
    };

    let mut steps: i64 = 1;
    let mut candidate = step_from_anchor(anchor, freq, interval, steps)?;
    while candidate <= today {
        steps += 1;
        candidate = step_from_anchor(anchor, freq, interval, steps)?;
    }

    Ok(candidate.to_string())
}

pub fn format_recurrence(freq: Option<&str>, interval: i64) -> String {
    let Some(freq) = freq.filter(|f| !f.is_empty()) else {
        return String::new();
    };
    let interval = interval.max(1);
    if interval == 1 {
        return match freq {
            "daily" => "Daily",
            "weekly" => "Weekly",
            "monthly" => "Monthly",
            "yearly" => "Yearly",
            _ => "",
        }
        .to_string();
    }
    let unit = match freq {
        "daily" => "days",
        "weekly" => "weeks",
        "monthly" => "months",
        "yearly" => "years",
        _ => return String::new(),
    };
    format!("Every {interval} {unit}")
}
