//! A per-second ceiling per session and per account, so a burst of reports is slowed in
//! memory before it reaches the database.
use std::{collections::HashMap, hash::Hash};
use uuid::Uuid;

const PER_SECOND: u8 = 5;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Slowed {
    /// Too many in this second.
    Limited,
    /// The table is full or the clock went back.
    Unavailable,
}

struct Window {
    second: i64,
    count: u8,
}

pub(crate) struct ReportRate {
    sessions: HashMap<[u8; 32], Window>,
    accounts: HashMap<Uuid, Window>,
    capacity: usize,
    last: i64,
}

impl ReportRate {
    pub fn new(capacity: usize) -> Self {
        Self {
            sessions: HashMap::new(),
            accounts: HashMap::new(),
            capacity,
            last: 0,
        }
    }

    pub fn session(&mut self, hash: [u8; 32], now: i64) -> Result<(), Slowed> {
        self.advance(now)?;
        permit(&mut self.sessions, hash, self.capacity, now)
    }

    pub fn account(&mut self, account: Uuid, now: i64) -> Result<(), Slowed> {
        self.advance(now)?;
        permit(&mut self.accounts, account, self.capacity, now)
    }

    fn advance(&mut self, now: i64) -> Result<(), Slowed> {
        if now < self.last {
            return Err(Slowed::Unavailable);
        }
        if now > self.last {
            // Only the current second matters, so older windows can go.
            self.sessions.retain(|_, window| window.second == now);
            self.accounts.retain(|_, window| window.second == now);
            self.last = now;
        }
        Ok(())
    }
}

fn permit<K: Eq + Hash>(
    windows: &mut HashMap<K, Window>,
    key: K,
    capacity: usize,
    now: i64,
) -> Result<(), Slowed> {
    if windows.len() >= capacity && !windows.contains_key(&key) {
        return Err(Slowed::Unavailable);
    }
    let window = windows.entry(key).or_insert(Window {
        second: now,
        count: 0,
    });
    if window.count >= PER_SECOND {
        return Err(Slowed::Limited);
    }
    window.count += 1;
    Ok(())
}

#[cfg(test)]
#[path = "../../tests/unit/report_rate.rs"]
mod tests;
