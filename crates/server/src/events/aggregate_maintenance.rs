use super::*;
use crate::{
    auth::AuthClock,
    operations::{JobOutcome, JobReporter},
};
use std::{sync::Arc, time::Duration};
use tokio::time::Instant;
pub struct AggregationCycle {
    pub current: Result<AggregateReport, MetricReadError>,
    pub rotating: Result<AggregateReport, MetricReadError>,
}
pub struct AggregationMaintenance {
    store: Arc<dyn AggregateStore>,
    clock: Arc<dyn AuthClock>,
    cursor: u8,
    reporter: Option<JobReporter>,
}
impl AggregationMaintenance {
    pub fn new(store: Arc<dyn AggregateStore>, clock: Arc<dyn AuthClock>) -> Self {
        Self {
            store,
            clock,
            cursor: 0,
            reporter: None,
        }
    }
    /// Also tells operators how each cycle ended.
    pub fn with_reporter(mut self, reporter: JobReporter) -> Self {
        self.reporter = Some(reporter);
        self
    }
    pub async fn run_cycle(&mut self) -> Result<AggregationCycle, MetricReadError> {
        let schedule = aggregate_schedule(self.clock.now(), self.cursor)?;
        self.cursor = (self.cursor + 1) % 23;
        let deadline = Instant::now() + Duration::from_secs(4);
        let work = async {
            let current = self.refresh(schedule[0], deadline).await;
            let rotating = self.refresh(schedule[1], deadline).await;
            Ok(AggregationCycle { current, rotating })
        };
        tokio::time::timeout_at(deadline, work)
            .await
            .unwrap_or(Err(MetricReadError::Unavailable))
    }
    async fn refresh(
        &self,
        target: (MetricKind, UtcDay),
        deadline: Instant,
    ) -> Result<AggregateReport, MetricReadError> {
        let allowance = deadline
            .saturating_duration_since(Instant::now())
            .min(Duration::from_secs(2));
        if allowance.is_zero() {
            return Err(MetricReadError::Unavailable);
        }
        let report =
            tokio::time::timeout(allowance, self.store.refresh(target.0, target.1, allowance))
                .await
                .unwrap_or(Err(MetricReadError::Unavailable))?;
        report.validate()?;
        if report.period != target.1 || report.snapshot.kind() != target.0 {
            return Err(EventError::Conflict.into());
        }
        Ok(report)
    }
    pub async fn run(mut self) {
        let mut ticks = tokio::time::interval(Duration::from_secs(60));
        ticks.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        loop {
            ticks.tick().await;
            let started = self.reporter.as_ref().map(JobReporter::now);
            let result = self.run_cycle().await;
            match &result {
                Ok(cycle) => {
                    report("current", &cycle.current);
                    report("rotating", &cycle.rotating);
                }
                Err(error) => report("cycle", &Err(*error)),
            }
            if let (Some(reporter), Some(started)) = (&self.reporter, started) {
                let (outcome, code) = cycle_outcome(&result);
                reporter.report(started, outcome, code).await;
            }
        }
    }
}
/// Incomplete data is the normal state of a new period, not a failed job.
pub fn cycle_outcome(
    result: &Result<AggregationCycle, MetricReadError>,
) -> (JobOutcome, &'static str) {
    let slots = match result {
        Ok(cycle) => [&cycle.current, &cycle.rotating],
        Err(error) => return (JobOutcome::Failed, code(&Err(*error))),
    };
    let failed = slots.iter().find(|slot| {
        !matches!(
            slot,
            Ok(_) | Err(MetricReadError::Policy(EventError::Incomplete))
        )
    });
    match failed {
        Some(slot) => (JobOutcome::Failed, code(slot)),
        None if slots.iter().any(|slot| slot.is_err()) => (JobOutcome::Succeeded, "incomplete"),
        None => (JobOutcome::Succeeded, "complete"),
    }
}
fn code(result: &Result<AggregateReport, MetricReadError>) -> &'static str {
    match result {
        Ok(_) => "complete",
        Err(MetricReadError::Unavailable) => "unavailable",
        Err(MetricReadError::Policy(EventError::Incomplete)) => "incomplete",
        Err(MetricReadError::Policy(EventError::Capacity)) => "capacity",
        Err(MetricReadError::Policy(EventError::Expired)) => "expired",
        Err(MetricReadError::Policy(EventError::Conflict)) => "conflict",
        Err(MetricReadError::Policy(_)) => "invalid",
    }
}
fn report(slot: &'static str, result: &Result<AggregateReport, MetricReadError>) {
    let code = code(result);
    eprintln!(
        "{}",
        serde_json::json!({"component":"product_metrics","slot":slot,"code":code})
    );
}
#[cfg(test)]
#[path = "../../tests/unit/aggregate_maintenance.rs"]
mod tests;
