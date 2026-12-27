use crate::{
    domain::{PURGE_EVERY, PURGE_MOST},
    ports::RetentionStore,
};
use std::sync::Arc;
use tokio::time::{MissedTickBehavior, interval};

/// Removes expired operator data once at start and then every `PURGE_EVERY`, until the task
/// is aborted. A failed pass was already logged by the store; the next one tries again.
pub async fn keep_retention(store: Arc<dyn RetentionStore>) {
    let mut every = interval(PURGE_EVERY);
    // A pass that ran late moves the next one back instead of running twice in a row.
    every.set_missed_tick_behavior(MissedTickBehavior::Delay);
    loop {
        every.tick().await;
        let _ = store.purge_expired(PURGE_MOST).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        domain::AdminError,
        ports::{PortFuture, Purged},
    };
    use std::{sync::Mutex, time::Duration};

    /// Fails its first pass, as a database that is still starting would.
    #[derive(Default)]
    struct Passes(Mutex<Vec<i64>>);
    impl RetentionStore for Passes {
        fn purge_expired(&self, batch: i64) -> PortFuture<'_, Purged> {
            let mut passes = self.0.lock().unwrap();
            passes.push(batch);
            let first = passes.len() == 1;
            Box::pin(async move {
                if first {
                    Err(AdminError::Unavailable)
                } else {
                    Ok(Purged::default())
                }
            })
        }
    }

    #[tokio::test(start_paused = true)]
    async fn passes_run_at_start_and_then_every_hour_even_after_a_failure() {
        let passes = Arc::new(Passes::default());
        let task = tokio::spawn(keep_retention(passes.clone()));
        let count = || passes.0.lock().unwrap().len();
        tokio::time::sleep(Duration::from_secs(1)).await;
        assert_eq!(count(), 1, "at start");
        tokio::time::sleep(PURGE_EVERY - Duration::from_secs(2)).await;
        assert_eq!(count(), 1, "not before the hour");
        tokio::time::sleep(Duration::from_secs(2)).await;
        assert_eq!(count(), 2, "after the first failed");
        tokio::time::sleep(PURGE_EVERY * 3).await;
        assert_eq!(count(), 5);
        assert!(
            passes
                .0
                .lock()
                .unwrap()
                .iter()
                .all(|batch| *batch == PURGE_MOST)
        );
        task.abort();
    }
}
