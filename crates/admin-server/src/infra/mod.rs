mod commands;
mod google;
mod live;
mod ops_client;
mod postgres;
mod webauthn;
pub use commands::*;
pub use google::*;
pub use live::*;
pub use postgres::*;
pub use webauthn::*;

pub struct SystemClock;
impl crate::ports::Clock for SystemClock {
    fn now(&self) -> i64 {
        // A clock before 1970 yields a time no session or flow can be valid at.
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .ok()
            .and_then(|elapsed| i64::try_from(elapsed.as_secs()).ok())
            .unwrap_or(-1)
    }
}
