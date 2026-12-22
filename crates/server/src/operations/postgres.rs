use super::{JobRun, JobRunFuture, JobRunStore, JobRunUnavailable};
use sqlx::PgPool;
use std::time::Duration;

/// Writes through the maintenance pool. The serving role may insert rows and remove expired
/// ones, but cannot change a row once written.
pub struct PgJobRuns {
    pool: PgPool,
}
impl PgJobRuns {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}
impl JobRunStore for PgJobRuns {
    fn record(&self, run: JobRun) -> JobRunFuture<'_> {
        Box::pin(async move {
            let write = sqlx::query(
                "WITH expired AS (
                   DELETE FROM ops_job_runs WHERE id IN (
                     SELECT id FROM ops_job_runs WHERE finished_at < now() - interval '7776000 seconds'
                     ORDER BY finished_at LIMIT 100))
                 INSERT INTO ops_job_runs(job,step,outcome,result_code,started_at,finished_at)
                 VALUES($1,$2,$3,$4,to_timestamp($5),to_timestamp($6))",
            )
            .bind(run.job.as_str())
            .bind(run.step)
            .bind(run.outcome.as_str())
            .bind(run.code)
            .bind(run.started_at as f64)
            .bind(run.finished_at as f64)
            .execute(&self.pool);
            match tokio::time::timeout(Duration::from_secs(2), write).await {
                Ok(Ok(_)) => Ok(()),
                _ => Err(JobRunUnavailable),
            }
        })
    }
}
