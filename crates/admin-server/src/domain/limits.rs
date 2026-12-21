use std::{
    collections::{HashMap, VecDeque},
    sync::{Mutex, PoisonError},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Decision {
    Allowed,
    /// `first` marks the refusal worth auditing, so a refused loop cannot fill the audit table.
    Denied {
        first: bool,
    },
}

#[derive(Default)]
struct Entry {
    accepted: VecDeque<i64>,
    refused: bool,
}

/// Sliding-window limit kept only in memory; keys such as addresses are never stored.
pub struct RateLimiter {
    limit: usize,
    window: i64,
    entries: Mutex<HashMap<String, Entry>>,
}
impl RateLimiter {
    pub const MAX_KEYS: usize = 1024;

    pub fn new(limit: usize, window: i64) -> Self {
        Self {
            limit,
            window,
            entries: Mutex::new(HashMap::new()),
        }
    }

    pub fn check(&self, key: &str, now: i64) -> Decision {
        let mut entries = self.entries.lock().unwrap_or_else(PoisonError::into_inner);
        if !entries.contains_key(key) && entries.len() >= Self::MAX_KEYS {
            let window = self.window;
            entries.retain(|_, entry| entry.accepted.back().is_some_and(|at| now - at < window));
            if entries.len() >= Self::MAX_KEYS {
                return Decision::Denied { first: false };
            }
        }
        let entry = entries.entry(key.into()).or_default();
        while entry
            .accepted
            .front()
            .is_some_and(|at| now - at >= self.window)
        {
            entry.accepted.pop_front();
        }
        if entry.accepted.len() < self.limit {
            entry.accepted.push_back(now);
            entry.refused = false;
            return Decision::Allowed;
        }
        let first = !entry.refused;
        entry.refused = true;
        Decision::Denied { first }
    }
}
