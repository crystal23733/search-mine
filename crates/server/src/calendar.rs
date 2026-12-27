//! UTC calendar days counted from the Unix epoch (ADR0117). Counting days keeps the whole
//! range up to 9999-12-31, which a time-zone-aware timestamp type stops short of.
use jiff::{Span, civil::Date};

const EPOCH: Date = jiff::civil::date(1970, 1, 1);
pub(crate) const DAY_SECONDS: i64 = 86_400;

/// The UTC day containing `seconds`, or `None` outside the years -9999 to 9999.
pub(crate) fn utc_day(seconds: i64) -> Option<Date> {
    let days = Span::new().try_days(seconds.div_euclid(DAY_SECONDS)).ok()?;
    EPOCH.checked_add(days).ok()
}

/// Seconds at the start of `day`, UTC.
pub(crate) fn day_start(day: Date) -> i64 {
    day.duration_since(EPOCH).as_secs()
}

/// `day` moved by whole days, or `None` past the years -9999 to 9999.
pub(crate) fn add_days(day: Date, days: i64) -> Option<Date> {
    day.checked_add(Span::new().try_days(days).ok()?).ok()
}
