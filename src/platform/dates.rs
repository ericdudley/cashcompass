use jiff::civil::Date;
use jiff::tz::TimeZone;
use jiff::Zoned;

pub fn local_timezone() -> TimeZone {
    let tz_name = std::env::var("CASHCOMPASS_TIMEZONE")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| "America/Los_Angeles".to_string());

    TimeZone::get(&tz_name)
        .unwrap_or_else(|_| TimeZone::get("America/Los_Angeles").unwrap_or(TimeZone::UTC))
}

pub fn local_today() -> Date {
    Zoned::now().with_time_zone(local_timezone()).date()
}

pub fn parse_iso_date(s: &str) -> Option<Date> {
    let cleaned = s.replace('_', "-");
    let prefix = cleaned.get(..10)?;
    prefix.parse::<Date>().ok()
}

pub fn fmt_date(yyyy_mm_dd: &str) -> String {
    match parse_iso_date(yyyy_mm_dd) {
        Some(d) => d.strftime("%b %d, %Y").to_string(),
        None => yyyy_mm_dd.to_string(),
    }
}

pub fn date_context_label(yyyy_mm_dd: &str, today: Option<Date>) -> String {
    let Some(target) = parse_iso_date(yyyy_mm_dd) else {
        return String::new();
    };
    let ref_today = today.unwrap_or_else(local_today);
    let diff_days = (target - ref_today).get_days();
    match diff_days {
        0 => "Today".to_string(),
        -1 => "Yesterday".to_string(),
        1 => "Tomorrow".to_string(),
        _ => target.strftime("%a").to_string(),
    }
}

pub fn fmt_date_with_context(yyyy_mm_dd: &str, today: Option<Date>) -> String {
    let formatted = fmt_date(yyyy_mm_dd);
    let ctx = date_context_label(yyyy_mm_dd, today);
    if ctx.is_empty() {
        formatted
    } else {
        format!("{ctx} · {formatted}")
    }
}

pub fn last_day_of_month(year: i16, month: i8) -> Date {
    let first = Date::new(year, month, 1).expect("valid year/month");
    Date::new(year, month, first.days_in_month()).expect("valid last day")
}

pub fn preset_to_dates(preset: &str) -> (String, String) {
    preset_to_dates_for(preset, local_today())
}

pub fn preset_to_dates_for(preset: &str, now: Date) -> (String, String) {
    let year = now.year();
    let month = now.month();

    match preset {
        "this_month" => {
            let first = Date::new(year, month, 1).unwrap();
            let last = last_day_of_month(year, month);
            (
                first.strftime("%Y_%m_%d").to_string(),
                last.strftime("%Y_%m_%d").to_string(),
            )
        }
        "last_month" => {
            let (py, pm) = if month == 1 {
                (year - 1, 12)
            } else {
                (year, month - 1)
            };
            let first = Date::new(py, pm, 1).unwrap();
            let last = last_day_of_month(py, pm);
            (
                first.strftime("%Y_%m_%d").to_string(),
                last.strftime("%Y_%m_%d").to_string(),
            )
        }
        "this_year" => (format!("{year:04}_01_01"), format!("{year:04}_12_31")),
        _ => (String::new(), String::new()),
    }
}
