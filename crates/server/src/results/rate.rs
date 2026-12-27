//! Twenty a second per session and per account for the result, daily, record, consent and
//! event routes. A key holds its place for a minute after its last request.
use crate::request_rate::{Limits, RequestRate, Slowed};
use liar_protocol::results::ResultError;
use uuid::Uuid;

pub(crate) struct ResultRate(RequestRate);

impl ResultRate {
    pub fn new(capacity: usize) -> Self {
        Self(RequestRate::new(Limits {
            per_second: 20,
            keep_seconds: 60,
            capacity,
        }))
    }
    pub fn session(&mut self, hash: [u8; 32], now: i64) -> Result<(), ResultError> {
        self.0.session(hash, now).map_err(error)
    }
    pub fn account(&mut self, account: Uuid, now: i64) -> Result<(), ResultError> {
        self.0.account(account, now).map_err(error)
    }
}

fn error(slowed: Slowed) -> ResultError {
    match slowed {
        Slowed::Limited => ResultError::RateLimited,
        Slowed::Unavailable => ResultError::Unavailable,
    }
}

#[cfg(test)]
#[path = "../../tests/unit/result_rate.rs"]
mod tests;
