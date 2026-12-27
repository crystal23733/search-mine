use liar_protocol::lobby::LobbyErrorCode;
use std::collections::HashMap;
use uuid::Uuid;
struct Window {
    start: i64,
    count: u8,
}
impl Window {
    fn permit(&mut self, now: i64, duration: i64, maximum: u8) -> Result<(), LobbyErrorCode> {
        if now - self.start >= duration {
            self.start = now;
            self.count = 0;
        }
        if self.count >= maximum {
            return Err(LobbyErrorCode::RateLimited);
        }
        self.count += 1;
        Ok(())
    }
}
struct Entry {
    burst: Window,
    joins: Window,
    seen: i64,
}
impl Entry {
    fn new(now: i64) -> Self {
        Self {
            burst: Window {
                start: now,
                count: 0,
            },
            joins: Window {
                start: now,
                count: 0,
            },
            seen: now,
        }
    }
}
pub(super) struct LobbyRate {
    sessions: HashMap<[u8; 32], Entry>,
    accounts: HashMap<Uuid, Entry>,
    capacity: usize,
    last: i64,
    public: Window,
    #[cfg(test)]
    sweeps: usize,
}
impl LobbyRate {
    pub fn new(capacity: usize) -> Self {
        Self {
            sessions: HashMap::new(),
            accounts: HashMap::new(),
            capacity,
            last: 0,
            public: Window { start: 0, count: 0 },
            #[cfg(test)]
            sweeps: 0,
        }
    }
    fn advance(&mut self, now: i64) -> Result<(), LobbyErrorCode> {
        if now < 0 || now < self.last {
            return Err(LobbyErrorCode::Unavailable);
        }
        // Whole seconds: nothing more expires within one, so the tables are swept only when the
        // second changes instead of under the lock of every request.
        if now > self.last {
            self.last = now;
            self.sessions.retain(|_, entry| now - entry.seen < 60);
            self.accounts.retain(|_, entry| now - entry.seen < 60);
            #[cfg(test)]
            {
                self.sweeps += 1;
            }
        }
        Ok(())
    }
    pub fn session(&mut self, hash: [u8; 32], now: i64) -> Result<(), LobbyErrorCode> {
        self.advance(now)?;
        if self.sessions.len() >= self.capacity && !self.sessions.contains_key(&hash) {
            return Err(LobbyErrorCode::Unavailable);
        }
        let entry = self.sessions.entry(hash).or_insert_with(|| Entry::new(now));
        entry.seen = now;
        entry.burst.permit(now, 1, 20)
    }
    pub fn account(&mut self, account: Uuid, join: bool, now: i64) -> Result<(), LobbyErrorCode> {
        self.advance(now)?;
        if self.accounts.len() >= self.capacity && !self.accounts.contains_key(&account) {
            return Err(LobbyErrorCode::Unavailable);
        }
        let entry = self
            .accounts
            .entry(account)
            .or_insert_with(|| Entry::new(now));
        entry.seen = now;
        entry.burst.permit(now, 1, 20)?;
        if join {
            entry.joins.permit(now, 60, 5)?;
        }
        Ok(())
    }

    pub fn public_list(&mut self, now: i64) -> Result<(), LobbyErrorCode> {
        self.advance(now)?;
        self.public.permit(now, 1, 32)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn saturation_preserves_live_limits_and_exact_expiry_frees_both_maps() {
        let mut rate = LobbyRate::new(2);
        let a = Uuid::new_v4();
        let b = Uuid::new_v4();
        let c = Uuid::new_v4();
        for (hash, account) in [([1; 32], a), ([2; 32], b)] {
            rate.session(hash, 100).unwrap();
            for _ in 0..5 {
                rate.account(account, true, 100).unwrap();
            }
        }
        assert_eq!(rate.session([3; 32], 100), Err(LobbyErrorCode::Unavailable));
        assert_eq!(
            rate.account(c, false, 100),
            Err(LobbyErrorCode::Unavailable)
        );
        assert_eq!(rate.account(a, true, 101), Err(LobbyErrorCode::RateLimited));
        rate.session([3; 32], 160).unwrap();
        rate.account(c, false, 160).unwrap();
        rate.account(a, true, 160).unwrap();
        assert_eq!(rate.session([4; 32], 159), Err(LobbyErrorCode::Unavailable));
    }
    #[test]
    fn the_public_list_moving_the_clock_still_lets_expired_keys_go() {
        let mut rate = LobbyRate::new(1);
        rate.session([1; 32], 100).unwrap();
        rate.public_list(160).unwrap();
        rate.session([2; 32], 160).unwrap();
    }
    #[test]
    fn old_keys_are_swept_once_a_second_however_many_requests_come_in_it() {
        let mut rate = LobbyRate::new(4096);
        for second in 1..=3 {
            rate.public_list(second).unwrap();
            for key in 0..10u8 {
                rate.session([key; 32], second).unwrap();
                rate.account(Uuid::from_u128(u128::from(key)), false, second)
                    .unwrap();
            }
        }
        assert_eq!(rate.sweeps, 3);
    }
}
