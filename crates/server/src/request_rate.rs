//! A per-second ceiling per session and per account, kept in memory so a burst is slowed
//! before it reaches the database. Each route chooses its ceiling and maps the refusal to its
//! own error.
use std::{collections::HashMap, hash::Hash};
use uuid::Uuid;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Slowed {
    /// Too many in this second.
    Limited,
    /// The table is full or the clock went back.
    Unavailable,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Limits {
    pub per_second: u8,
    /// How long a key holds its place in the table after its last request. It counts toward
    /// `capacity` all that time, so a flood of new keys is refused instead of evicting live ones.
    pub keep_seconds: i64,
    pub capacity: usize,
}

struct Window {
    second: i64,
    count: u8,
}

pub(crate) struct RequestRate {
    sessions: HashMap<[u8; 32], Window>,
    accounts: HashMap<Uuid, Window>,
    limits: Limits,
    last: i64,
    #[cfg(test)]
    sweeps: usize,
}

impl RequestRate {
    pub fn new(limits: Limits) -> Self {
        Self {
            sessions: HashMap::new(),
            accounts: HashMap::new(),
            limits,
            last: 0,
            #[cfg(test)]
            sweeps: 0,
        }
    }

    pub fn session(&mut self, hash: [u8; 32], now: i64) -> Result<(), Slowed> {
        self.advance(now)?;
        permit(&mut self.sessions, hash, self.limits, now)
    }

    pub fn account(&mut self, account: Uuid, now: i64) -> Result<(), Slowed> {
        self.advance(now)?;
        permit(&mut self.accounts, account, self.limits, now)
    }

    fn advance(&mut self, now: i64) -> Result<(), Slowed> {
        if now < self.last {
            return Err(Slowed::Unavailable);
        }
        // Time is counted in whole seconds, so within one second nothing more can expire: the
        // tables are swept once, when the second changes, not under the lock of every request.
        if now > self.last {
            self.last = now;
            let keep = self.limits.keep_seconds;
            self.sessions.retain(|_, window| now - window.second < keep);
            self.accounts.retain(|_, window| now - window.second < keep);
            #[cfg(test)]
            {
                self.sweeps += 1;
            }
        }
        Ok(())
    }
}

fn permit<K: Eq + Hash>(
    windows: &mut HashMap<K, Window>,
    key: K,
    limits: Limits,
    now: i64,
) -> Result<(), Slowed> {
    if windows.len() >= limits.capacity && !windows.contains_key(&key) {
        return Err(Slowed::Unavailable);
    }
    let window = windows.entry(key).or_insert(Window {
        second: now,
        count: 0,
    });
    if window.second < now {
        window.second = now;
        window.count = 0;
    }
    if window.count >= limits.per_second {
        return Err(Slowed::Limited);
    }
    window.count += 1;
    Ok(())
}

#[cfg(test)]
#[path = "../tests/unit/request_rate.rs"]
mod tests;
