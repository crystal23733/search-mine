//! How long operator data is kept (ADR0116). The year itself is applied by the database;
//! it is the proposal awaiting legal review (#342).
use std::time::Duration;

/// Rows of each kind one pass may remove.
pub const PURGE_MOST: i64 = 1000;
/// How often the operator service looks for expired rows, after a first pass at start.
pub const PURGE_EVERY: Duration = Duration::from_secs(3600);
