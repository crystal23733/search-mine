use super::*;
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};

struct Clock(AtomicI64);
impl AuthClock for Clock {
    fn now(&self) -> i64 {
        self.0.load(Ordering::SeqCst)
    }
}

#[derive(Default)]
struct Store {
    rows: Mutex<Vec<JobRun>>,
    down: AtomicBool,
}
impl JobRunStore for Store {
    fn record(&self, run: JobRun) -> JobRunFuture<'_> {
        let down = self.down.load(Ordering::SeqCst);
        if !down {
            self.rows.lock().unwrap().push(run);
        }
        Box::pin(async move { if down { Err(JobRunUnavailable) } else { Ok(()) } })
    }
}

#[test]
fn a_repeating_job_is_kept_at_its_first_result_each_change_and_hourly() {
    use JobOutcome::*;
    let mut policy = RecordingPolicy::default();
    assert!(policy.due(Succeeded, 1_000));
    policy.recorded(Succeeded, 1_000);
    assert!(!policy.due(Succeeded, 1_060));
    assert!(!policy.due(Succeeded, 1_000 + QUIET_REPEAT_SECONDS - 1));
    assert!(policy.due(Succeeded, 1_000 + QUIET_REPEAT_SECONDS));
    assert!(policy.due(Failed, 1_060), "a failure is never held back");
    assert!(policy.due(Succeeded, 999), "a clock moving backwards");
    policy.recorded(Failed, 1_060);
    assert!(!policy.due(Failed, 1_120));
    assert!(policy.due(Succeeded, 1_120), "and neither is the recovery");
}

#[tokio::test]
async fn reporting_writes_codes_and_times_and_retries_after_a_failed_write() {
    let clock = Arc::new(Clock(AtomicI64::new(5_000)));
    let store = Arc::new(Store::default());
    let reporter = JobReporter::new(
        store.clone(),
        clock.clone(),
        JobKind::Retention,
        "event_retention",
    );
    assert_eq!(reporter.now(), 5_000);
    clock.0.store(5_002, Ordering::SeqCst);
    assert!(
        reporter
            .report(5_000, JobOutcome::Succeeded, "complete")
            .await
    );
    assert_eq!(
        store.rows.lock().unwrap()[0],
        JobRun {
            job: JobKind::Retention,
            step: "event_retention",
            outcome: JobOutcome::Succeeded,
            code: "complete",
            started_at: 5_000,
            finished_at: 5_002,
        }
    );
    clock.0.store(5_060, Ordering::SeqCst);
    assert!(
        !reporter
            .report(5_058, JobOutcome::Succeeded, "complete")
            .await
    );

    store.down.store(true, Ordering::SeqCst);
    clock.0.store(5_120, Ordering::SeqCst);
    assert!(
        !reporter
            .report(5_118, JobOutcome::Failed, "unavailable")
            .await
    );
    store.down.store(false, Ordering::SeqCst);
    clock.0.store(5_180, Ordering::SeqCst);
    assert!(
        reporter
            .report(5_178, JobOutcome::Failed, "unavailable")
            .await,
        "the failure that could not be written is written on the next cycle"
    );
    // A clock that jumps back never yields a run that ends before it starts.
    clock.0.store(4_000, Ordering::SeqCst);
    assert!(
        reporter
            .report(5_200, JobOutcome::Succeeded, "complete")
            .await
    );
    let rows = store.rows.lock().unwrap();
    assert_eq!(rows.len(), 3);
    assert_eq!((rows[2].started_at, rows[2].finished_at), (5_200, 5_200));
    assert_eq!(
        (JobKind::Metrics.as_str(), JobOutcome::Failed.as_str()),
        ("metrics", "failed")
    );
}
