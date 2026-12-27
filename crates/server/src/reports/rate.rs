//! A per-second ceiling per session and per account, so a burst of reports is slowed in
//! memory before it reaches the database.
pub(crate) use crate::request_rate::Slowed;
use crate::request_rate::{Limits, RequestRate};

/// Five a second. Only the current second matters, so older keys go when it changes.
pub(crate) fn report_rate(capacity: usize) -> RequestRate {
    RequestRate::new(Limits {
        per_second: 5,
        keep_seconds: 1,
        capacity,
    })
}

#[cfg(test)]
#[path = "../../tests/unit/report_rate.rs"]
mod tests;
