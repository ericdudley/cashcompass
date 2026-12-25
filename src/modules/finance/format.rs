fn format_with_commas(n: u128) -> String {
    let s = n.to_string();
    let bytes = s.as_bytes();
    let len = bytes.len();
    let mut out = String::with_capacity(len + len / 3);
    for (i, &b) in bytes.iter().enumerate() {
        if i > 0 && (len - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(b as char);
    }
    out
}

pub fn cents_abs(cents: i64) -> String {
    let abs_cents = cents.unsigned_abs() as u128;
    let dollars = abs_cents / 100;
    let c = abs_cents % 100;
    format!("${}.{:02}", format_with_commas(dollars), c)
}

pub fn cents_dollars(cents: i64) -> String {
    if cents < 0 {
        format!("-{}", cents_abs(cents))
    } else {
        cents_abs(cents)
    }
}

pub fn cents_display(cents: i64) -> String {
    if cents >= 0 {
        format!("+{}", cents_abs(cents))
    } else {
        format!("-{}", cents_abs(cents))
    }
}

pub fn cents_diff(cents: i64) -> String {
    if cents > 0 {
        format!("+{}", cents_abs(cents))
    } else if cents < 0 {
        format!("-{}", cents_abs(cents))
    } else {
        cents_abs(cents)
    }
}

pub fn cents_input(cents: i64) -> String {
    let abs_cents = cents.unsigned_abs();
    let dollars = abs_cents / 100;
    let c = abs_cents % 100;
    format!("{dollars}.{c:02}")
}

/// Exact decimal string -> i64 cents with ROUND_HALF_UP matching Python's Decimal.
pub fn parse_cents(raw: &str) -> Result<i64, String> {
    let cleaned = raw.replace(['$', ','], "");
    let s = cleaned.trim();
    if s.is_empty() {
        return Err("amount must be a valid number within the supported range".to_string());
    }

    let (neg, rest) = if let Some(r) = s.strip_prefix('-') {
        (true, r)
    } else if let Some(r) = s.strip_prefix('+') {
        (false, r)
    } else {
        (false, s)
    };

    if rest.is_empty() {
        return Err("amount must be a valid number within the supported range".to_string());
    }

    // Reject scientific notation or non-decimal characters
    let mut parts = rest.split('.');
    let int_part = parts.next().unwrap_or("");
    let frac_part = parts.next();
    if parts.next().is_some() {
        return Err("amount must be a valid number within the supported range".to_string());
    }
    if int_part.is_empty() && frac_part.is_none_or(str::is_empty) {
        return Err("amount must be a valid number within the supported range".to_string());
    }
    if !int_part.bytes().all(|b| b.is_ascii_digit()) {
        return Err("amount must be a valid number within the supported range".to_string());
    }
    let frac = frac_part.unwrap_or("");
    if !frac.bytes().all(|b| b.is_ascii_digit()) {
        return Err("amount must be a valid number within the supported range".to_string());
    }

    let mut whole: i128 = 0;
    for b in int_part.bytes() {
        whole = whole
            .checked_mul(10)
            .and_then(|v| v.checked_add(i128::from(b - b'0')))
            .ok_or_else(|| "amount is outside the supported range".to_string())?;
    }

    let fbytes = frac.as_bytes();
    let d1 = fbytes.first().map(|b| i128::from(b - b'0')).unwrap_or(0);
    let d2 = fbytes.get(1).map(|b| i128::from(b - b'0')).unwrap_or(0);
    let d3 = fbytes.get(2).map(|b| b - b'0').unwrap_or(0);
    let round_up = d3 >= 5;

    let mut total: i128 = whole
        .checked_mul(100)
        .and_then(|v| v.checked_add(d1 * 10 + d2))
        .and_then(|v| v.checked_add(if round_up { 1 } else { 0 }))
        .ok_or_else(|| "amount is outside the supported range".to_string())?;

    if neg {
        total = -total;
    }

    i64::try_from(total).map_err(|_| "amount is outside the supported range".to_string())
}

/// Strict parser for budget limits: non-negative, at most 2 decimal places, blank -> None.
pub fn parse_budget_limit(raw: &str) -> Result<Option<i64>, String> {
    let s = raw.trim();
    if s.is_empty() {
        return Ok(None);
    }
    let err =
        || "budget limits must be non-negative amounts with at most two decimal places".to_string();
    if s.starts_with('-') {
        return Err(err());
    }
    let rest = s.strip_prefix('+').unwrap_or(s);
    if rest.is_empty() {
        return Err(err());
    }
    let mut parts = rest.split('.');
    let int_part = parts.next().unwrap_or("");
    let frac_part = parts.next();
    if parts.next().is_some() {
        return Err(err());
    }
    if int_part.is_empty() && frac_part.is_none_or(str::is_empty) {
        return Err(err());
    }
    if !int_part.bytes().all(|b| b.is_ascii_digit()) {
        return Err(err());
    }
    let frac = frac_part.unwrap_or("");
    if !frac.bytes().all(|b| b.is_ascii_digit()) {
        return Err(err());
    }
    // Check that any digits beyond 2 decimal places are zero
    if frac.len() > 2 && frac.as_bytes()[2..].iter().any(|&b| b != b'0') {
        return Err(err());
    }

    let mut whole: i128 = 0;
    for b in int_part.bytes() {
        whole = whole
            .checked_mul(10)
            .and_then(|v| v.checked_add(i128::from(b - b'0')))
            .ok_or_else(err)?;
    }
    let fbytes = frac.as_bytes();
    let d1 = fbytes.first().map(|b| i128::from(b - b'0')).unwrap_or(0);
    let d2 = fbytes.get(1).map(|b| i128::from(b - b'0')).unwrap_or(0);
    let total = whole
        .checked_mul(100)
        .and_then(|v| v.checked_add(d1 * 10 + d2))
        .ok_or_else(err)?;
    let cents = i64::try_from(total).map_err(|_| err())?;
    if cents < 0 {
        return Err(err());
    }
    Ok(Some(cents))
}
