//! What the server tells operators about its own work. Nothing here changes how a game is played.
mod job_runs;
mod postgres;

pub use job_runs::*;
pub use postgres::*;
