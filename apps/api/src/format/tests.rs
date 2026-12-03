use super::*;

#[test]
fn writes_an_amount_in_its_currency_units() {
    assert_eq!(amount_text(0, 9), "0.00");
    assert_eq!(amount_text(12_345_678_901, 9), "12.345678901");
    assert_eq!(amount_text(12_000_000, 6), "12.00");
    assert_eq!(amount_text(1, 6), "0.000001");
    assert_eq!(amount_text(150, 2), "1.50");
}

#[test]
fn dates_are_iso_8601_utc() {
    assert_eq!(iso_utc(0), "1970-01-01T00:00:00Z");
    // A leap day, and the year boundary that follows it.
    assert_eq!(iso_utc(1_709_164_800), "2024-02-29T00:00:00Z");
    assert_eq!(iso_utc(1_767_225_600), "2026-01-01T00:00:00Z");
    assert_eq!(iso_utc(1_767_225_601), "2026-01-01T00:00:01Z");
    // Four hours of a day, in seconds.
    assert_eq!(iso_utc(1_767_225_600 + 14_399), "2026-01-01T03:59:59Z");
    // Far future, past 2100's skipped leap day.
    assert_eq!(iso_utc(4_107_542_400), "2100-03-01T00:00:00Z");
    // Nothing predates the epoch here: a row without a time reads as it.
    assert_eq!(iso_utc(-5), "1970-01-01T00:00:00Z");
}

#[test]
fn parses_a_day_at_utc_midnight() {
    assert_eq!(day_start("1970-01-01"), Some(0));
    assert_eq!(day_start("2024-02-29"), Some(1_709_164_800));
    assert_eq!(day_start("2026-01-01"), Some(1_767_225_600));
    // Every day it parses reads back as itself.
    for day in ["2024-02-29", "2025-12-31", "2026-12-01"] {
        let start = day_start(day).expect("a real day");
        assert!(iso_utc(start).starts_with(day), "{day}");
    }
}

#[test]
fn refuses_text_that_is_not_a_real_day() {
    for bad in [
        "",
        "2026-1-1",
        "2026-13-01",
        "2026-00-10",
        "2026-02-30",
        "2025-02-29",
        "2026-04-31",
        "today",
        "2026-01-01T00:00:00Z",
    ] {
        assert_eq!(day_start(bad), None, "{bad}");
    }
}

#[test]
fn a_readable_time_names_the_month_and_the_zone() {
    assert_eq!(readable_utc(1_767_225_600), "1 January 2026, 00:00 UTC");
    assert_eq!(readable_utc(1_764_584_849), "1 December 2025, 10:27 UTC");
    assert_eq!(readable_utc(-5), "1 January 1970, 00:00 UTC");
}
