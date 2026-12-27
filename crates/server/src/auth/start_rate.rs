//! Sign-in starts and callbacks per browser: five starts and twenty callbacks in a five-minute
//! window counted from the first one, for at most 4096 browser windows at once.
use std::collections::HashMap;

const WINDOW: i64 = 300;
const CAPACITY: usize = 4096;

#[derive(Default)]
pub(super) struct StartRate {
    windows: HashMap<([u8; 32], bool), (i64, u8)>,
    swept: Option<i64>,
    #[cfg(test)]
    sweeps: usize,
}

impl StartRate {
    /// `false` when this browser used up its window or the table is full.
    pub(super) fn permit(&mut self, browser: [u8; 32], callback: bool, now: i64) -> bool {
        // Whole seconds: at the same `now` a second sweep finds nothing, so it runs once per
        // distinct second. A window opened after `now` means the clock went back; it goes too.
        if self.swept != Some(now) {
            self.windows
                .retain(|_, (created, _)| now >= *created && now - *created < WINDOW);
            self.swept = Some(now);
            #[cfg(test)]
            {
                self.sweeps += 1;
            }
        }
        let key = (browser, callback);
        if self.windows.len() >= CAPACITY && !self.windows.contains_key(&key) {
            return false;
        }
        let (_, count) = self.windows.entry(key).or_insert((now, 0));
        let max = if callback { 20 } else { 5 };
        if *count >= max {
            return false;
        }
        *count += 1;
        true
    }
}

#[cfg(test)]
#[path = "../../tests/unit/auth_start_rate.rs"]
mod tests;
