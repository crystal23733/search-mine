use super::{ClientActionPurpose, ClientDraft, EventError, EventId, ProductEvent, Purpose};
use crate::calendar::{add_days, day_start, utc_day};
use jiff::{Span, civil::Date};
use serde::Serialize;
use uuid::Uuid;

pub const RAW_EVENT_SECONDS: i64 = 30 * 86400;
pub const MAX_EVENT_TIMESTAMP: i64 = 253402300799;
pub(super) fn valid_timestamp(value: i64) -> Result<(), EventError> {
    if !(0..=MAX_EVENT_TIMESTAMP).contains(&value) {
        return Err(EventError::Invalid);
    }
    Ok(())
}
/// A UTC calendar day. Outside this module only its methods reach the date library (ADR0117).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct UtcDay(Date);
impl UtcDay {
    /// `YYYY-MM-DD` from 1970 to 9999, written exactly as it is printed.
    pub fn parse(value: &str) -> Result<Self, EventError> {
        let day: Date = value.parse().map_err(|_| EventError::Invalid)?;
        if !(1970..=9999).contains(&day.year()) || day.to_string() != value {
            return Err(EventError::Invalid);
        }
        Ok(Self(day))
    }
    pub fn from_timestamp(value: i64) -> Result<Self, EventError> {
        valid_timestamp(value)?;
        utc_day(value).map(Self).ok_or(EventError::Invalid)
    }
    pub fn start(self) -> i64 {
        day_start(self.0)
    }
    pub(super) fn plus_days(self, days: i64) -> Result<Self, EventError> {
        add_days(self.0, days).map(Self).ok_or(EventError::Invalid)
    }
    pub(super) fn minus_days(self, days: i64) -> Result<Self, EventError> {
        self.plus_days(-days)
    }
    pub(super) fn is_monday(self) -> bool {
        self.0.weekday() == jiff::civil::Weekday::Monday
    }
    /// The Monday that begins this day's week.
    pub(super) fn week_start(self) -> Result<Self, EventError> {
        self.minus_days(i64::from(self.0.weekday().to_monday_zero_offset()))
    }
}
impl std::fmt::Display for UtcDay {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(f)
    }
}
impl Serialize for UtcDay {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConsentState {
    Unknown,
    Denied,
    Failed,
    Granted {
        revision: Uuid,
        valid_from: i64,
        expires_at: i64,
    },
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ConsentSnapshot {
    pub subject: Option<EventId>,
    pub analytics: ConsentState,
    pub advertising: ConsentState,
}
impl Default for ConsentSnapshot {
    fn default() -> Self {
        Self {
            subject: None,
            analytics: ConsentState::Unknown,
            advertising: ConsentState::Unknown,
        }
    }
}
pub fn admit_client(
    draft: ClientDraft,
    snapshot: ConsentSnapshot,
    now: i64,
) -> Result<ProductEvent, EventError> {
    raw_event_alive(draft.occurred_at, now)?;
    if snapshot.subject != Some(draft.session_key) {
        return Err(EventError::Consent);
    }
    let state = match draft.event.purpose() {
        Purpose::Analytics => snapshot.analytics,
        Purpose::Advertising => snapshot.advertising,
        Purpose::Essential => return Err(EventError::Consent),
    };
    if let ConsentState::Granted {
        revision,
        valid_from,
        expires_at,
    } = state
    {
        valid_timestamp(valid_from)?;
        valid_timestamp(expires_at)?;
        if !revision.is_nil() && valid_from <= draft.occurred_at && now < expires_at {
            return Ok(ProductEvent::optional(draft));
        }
    }
    Err(EventError::Consent)
}
pub fn raw_event_alive(occurred_at: i64, now: i64) -> Result<(), EventError> {
    valid_timestamp(occurred_at)?;
    valid_timestamp(now)?;
    if now < occurred_at {
        return Err(EventError::Invalid);
    }
    if now - occurred_at >= RAW_EVENT_SECONDS {
        return Err(EventError::Expired);
    }
    Ok(())
}
pub fn aggregate_expires_at(day: UtcDay) -> Result<i64, EventError> {
    // A shorter month ends on its last day: 13 months after Jan 31 is Feb 28 or 29.
    // Past 9999-12-31 the addition itself fails.
    let expiry = day
        .0
        .checked_add(Span::new().months(13))
        .map_err(|_| EventError::Invalid)?;
    Ok(UtcDay(expiry).start())
}
pub fn aggregate_alive(day: UtcDay, now: i64) -> Result<(), EventError> {
    valid_timestamp(now)?;
    if now < day.start() {
        return Err(EventError::Invalid);
    }
    if now >= aggregate_expires_at(day)? {
        return Err(EventError::Expired);
    }
    Ok(())
}

#[cfg(test)]
#[path = "../../tests/unit/event_policy.rs"]
mod tests;
