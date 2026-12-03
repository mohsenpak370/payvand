//! The formatters a receipt and an export both need: an amount in a
//! currency's own units, and a UTC timestamp, ISO-8601 or readable.
//!
//! They are here rather than behind a dependency because each is one function:
//! a date crate for a timestamp, or a decimal crate for integer arithmetic that
//! `u64` already does exactly. Both are pure, so both are tested on their own.

/// `12345678` with 6 decimals → `"12.345678"`. Trailing zeros are trimmed, but
/// at least two decimals stay, so an amount never reads as a count of coins.
pub(crate) fn amount_text(amount: u64, decimals: u8) -> String {
    // At least two decimals, so an amount never reads as a count of coins, and
    // at most 18, the largest power of ten a `u64` holds.
    let places = usize::from(decimals).clamp(2, 18);
    let factor = 10u64.pow(places as u32);
    let whole = amount / factor;
    let mut fraction = format!("{:0width$}", amount % factor, width = places);
    while fraction.len() > 2 && fraction.ends_with('0') {
        fraction.pop();
    }
    format!("{whole}.{fraction}")
}

/// `2026-12-01T10:27:29Z`, from a unix timestamp.
///
/// A negative timestamp is clamped to the epoch: nothing here predates it, and a
/// row with no time is better shown as the epoch than as a date in 1969.
pub(crate) fn iso_utc(unix: i64) -> String {
    let secs = unix.max(0);
    let (year, month, day) = civil_from_days(secs / 86_400);
    let rest = secs % 86_400;
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z",
        rest / 3600,
        (rest % 3600) / 60,
        rest % 60
    )
}

/// `1 January 2026, 10:27 UTC`: the same instant as [`iso_utc`], for a person
/// to read rather than a program to parse.
pub(crate) fn readable_utc(unix: i64) -> String {
    const MONTHS: [&str; 12] = [
        "January",
        "February",
        "March",
        "April",
        "May",
        "June",
        "July",
        "August",
        "September",
        "October",
        "November",
        "December",
    ];
    let secs = unix.max(0);
    let (year, month, day) = civil_from_days(secs / 86_400);
    let rest = secs % 86_400;
    format!(
        "{day} {} {year}, {:02}:{:02} UTC",
        MONTHS[(month - 1) as usize],
        rest / 3600,
        (rest % 3600) / 60
    )
}

/// The unix timestamp of `YYYY-MM-DD` at 00:00:00 UTC, or `None` when the text
/// is not a day that exists.
pub(crate) fn day_start(day: &str) -> Option<i64> {
    let bytes = day.as_bytes();
    if bytes.len() != 10 || bytes[4] != b'-' || bytes[7] != b'-' {
        return None;
    }
    let year: i64 = day.get(0..4)?.parse().ok()?;
    let month: u32 = day.get(5..7)?.parse().ok()?;
    let date: u32 = day.get(8..10)?.parse().ok()?;
    if !(1..=12).contains(&month) || date == 0 || date > days_in_month(year, month) {
        return None;
    }
    Some(days_from_civil(year, month, date) * 86_400)
}

fn days_in_month(year: i64, month: u32) -> u32 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        _ if is_leap(year) => 29,
        _ => 28,
    }
}

fn is_leap(year: i64) -> bool {
    (year % 4 == 0 && year % 100 != 0) || year % 400 == 0
}

/// Days since 1970-01-01 → (year, month, day). Howard Hinnant's civil-from-days,
/// which is a handful of integer operations and correct for every year this will
/// ever see.
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let year = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let date = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if month <= 2 { year + 1 } else { year }, month, date)
}

/// The inverse: a civil date → days since 1970-01-01.
fn days_from_civil(year: i64, month: u32, date: u32) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = if year >= 0 { year } else { year - 399 } / 400;
    let yoe = year - era * 400;
    let mp = if month > 2 { month - 3 } else { month + 9 } as i64;
    let doy = (153 * mp + 2) / 5 + i64::from(date) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

#[cfg(test)]
mod tests;
