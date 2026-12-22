use crate::auth::AuthClock;
use std::{
    future::Future,
    pin::Pin,
    sync::{Arc, Mutex},
};

/// A repeating job that keeps the same result is written down once an hour.
pub const QUIET_REPEAT_SECONDS: i64 = 3_600;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JobKind {
    Retention,
    Metrics,
}
impl JobKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Retention => "retention",
            Self::Metrics => "metrics",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JobOutcome {
    Succeeded,
    Failed,
}
impl JobOutcome {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Succeeded => "succeeded",
            Self::Failed => "failed",
        }
    }
}

/// One finished cycle. Codes are fixed words, so no path, count or person can reach the row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct JobRun {
    pub job: JobKind,
    pub step: &'static str,
    pub outcome: JobOutcome,
    pub code: &'static str,
    pub started_at: i64,
    pub finished_at: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct JobRunUnavailable;

pub type JobRunFuture<'a> =
    Pin<Box<dyn Future<Output = Result<(), JobRunUnavailable>> + Send + 'a>>;

pub trait JobRunStore: Send + Sync {
    fn record(&self, run: JobRun) -> JobRunFuture<'_>;
}

/// Which cycles of a repeating job are worth a row.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RecordingPolicy {
    last: Option<(JobOutcome, i64)>,
}
impl RecordingPolicy {
    /// The first result, every change, and an hourly sign of life. A clock that moved
    /// backwards cannot silence the job either.
    pub fn due(&self, outcome: JobOutcome, now: i64) -> bool {
        match self.last {
            None => true,
            Some((last, at)) => last != outcome || now < at || now - at >= QUIET_REPEAT_SECONDS,
        }
    }
    pub fn recorded(&mut self, outcome: JobOutcome, at: i64) {
        self.last = Some((outcome, at));
    }
}

/// Reports one step of a server job. Reporting never changes what the job did.
pub struct JobReporter {
    store: Arc<dyn JobRunStore>,
    clock: Arc<dyn AuthClock>,
    job: JobKind,
    step: &'static str,
    policy: Mutex<RecordingPolicy>,
}
impl JobReporter {
    pub fn new(
        store: Arc<dyn JobRunStore>,
        clock: Arc<dyn AuthClock>,
        job: JobKind,
        step: &'static str,
    ) -> Self {
        Self {
            store,
            clock,
            job,
            step,
            policy: Mutex::default(),
        }
    }

    pub fn now(&self) -> i64 {
        self.clock.now()
    }

    /// Returns whether a row was written. A failed write is tried again on the next cycle.
    pub async fn report(&self, started_at: i64, outcome: JobOutcome, code: &'static str) -> bool {
        let finished_at = self.clock.now().max(started_at);
        let due = self
            .policy
            .lock()
            .map(|policy| policy.due(outcome, finished_at))
            .unwrap_or(true);
        if !due {
            return false;
        }
        let run = JobRun {
            job: self.job,
            step: self.step,
            outcome,
            code,
            started_at,
            finished_at,
        };
        if self.store.record(run).await.is_err() {
            return false;
        }
        if let Ok(mut policy) = self.policy.lock() {
            policy.recorded(outcome, finished_at);
        }
        true
    }
}

#[cfg(test)]
#[path = "../../tests/unit/job_runs.rs"]
mod tests;
