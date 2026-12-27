use super::*;

fn limits(per_second: u8, keep_seconds: i64, capacity: usize) -> Limits {
    Limits {
        per_second,
        keep_seconds,
        capacity,
    }
}

#[test]
fn the_ceiling_is_per_second_per_key_and_the_next_second_starts_afresh() {
    let mut rate = RequestRate::new(limits(3, 60, 4));
    let account = Uuid::from_u128(1);
    for _ in 0..3 {
        assert_eq!(rate.session([1; 32], 10), Ok(()));
        assert_eq!(rate.account(account, 10), Ok(()));
    }
    assert_eq!(rate.session([1; 32], 10), Err(Slowed::Limited));
    assert_eq!(rate.account(account, 10), Err(Slowed::Limited));
    assert_eq!(rate.session([2; 32], 10), Ok(()));
    assert_eq!(rate.session([1; 32], 11), Ok(()));
    assert_eq!(rate.account(account, 11), Ok(()));
}

#[test]
fn a_key_holds_its_place_for_the_kept_seconds_and_a_clock_going_back_refuses() {
    let mut rate = RequestRate::new(limits(1, 60, 1));
    assert_eq!(rate.session([1; 32], 100), Ok(()));
    assert_eq!(rate.session([2; 32], 159), Err(Slowed::Unavailable));
    assert_eq!(rate.session([2; 32], 160), Ok(()));
    assert_eq!(rate.session([1; 32], 159), Err(Slowed::Unavailable));
    assert_eq!(
        rate.account(Uuid::from_u128(1), -1),
        Err(Slowed::Unavailable)
    );
    // Sessions and accounts are counted apart.
    assert_eq!(rate.account(Uuid::from_u128(1), 160), Ok(()));
}

#[test]
fn old_keys_are_swept_once_a_second_however_many_requests_come_in_it() {
    let mut rate = RequestRate::new(limits(200, 1, 4096));
    for second in 1..=3 {
        for key in 0..100u8 {
            rate.session([key; 32], second).unwrap();
            rate.account(Uuid::from_u128(u128::from(key)), second)
                .unwrap();
        }
    }
    assert_eq!(rate.sweeps, 3);
}

/// What the limiter did before it swept only on a new second: sweep before every request.
struct EveryRequest {
    sessions: std::collections::HashMap<[u8; 32], (i64, u8)>,
    limits: Limits,
    last: i64,
}

impl EveryRequest {
    fn session(&mut self, key: [u8; 32], now: i64) -> Result<(), Slowed> {
        if now < self.last {
            return Err(Slowed::Unavailable);
        }
        self.last = now;
        let keep = self.limits.keep_seconds;
        self.sessions.retain(|_, (second, _)| now - *second < keep);
        if self.sessions.len() >= self.limits.capacity && !self.sessions.contains_key(&key) {
            return Err(Slowed::Unavailable);
        }
        let (second, count) = self.sessions.entry(key).or_insert((now, 0));
        if *second < now {
            *second = now;
            *count = 0;
        }
        if *count >= self.limits.per_second {
            return Err(Slowed::Limited);
        }
        *count += 1;
        Ok(())
    }
}

#[test]
fn sweeping_once_a_second_answers_exactly_as_sweeping_before_every_request() {
    for keep_seconds in [1, 3, 60] {
        let mut rate = RequestRate::new(limits(2, keep_seconds, 5));
        let mut model = EveryRequest {
            sessions: Default::default(),
            limits: limits(2, keep_seconds, 5),
            last: 0,
        };
        let mut seed = 0x2545_f491_u64;
        let mut now = 0;
        for _ in 0..5000 {
            seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
            let roll = (seed >> 33) as u32;
            // Mostly the same second, sometimes forward, rarely back.
            now += match roll % 16 {
                0..=11 => 0,
                12..=14 => i64::from(roll % 5),
                _ => -1,
            };
            let key = [(roll >> 8) as u8 % 9; 32];
            assert_eq!(
                rate.session(key, now),
                model.session(key, now),
                "{keep_seconds} {now}"
            );
        }
    }
}
