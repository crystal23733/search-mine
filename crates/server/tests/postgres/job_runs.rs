use super::*;
use liar_server::operations::*;

fn run(step: &'static str, outcome: JobOutcome, code: &'static str, at: i64) -> JobRun {
    JobRun {
        job: JobKind::Retention,
        step,
        outcome,
        code,
        started_at: at - 2,
        finished_at: at,
    }
}

#[tokio::test]
#[ignore = "requires real PostgreSQL; executed in database CI"]
async fn job_runs_keep_codes_for_ninety_days_and_refuse_anything_else() {
    let pool = auth_pool().await;
    let now: i64 = sqlx::query_scalar("SELECT floor(EXTRACT(EPOCH FROM now()))::bigint")
        .fetch_one(&pool)
        .await
        .unwrap();
    // Rows a little past and a little short of ninety days.
    for days in [91, 89] {
        sqlx::query("INSERT INTO ops_job_runs(job,step,outcome,result_code,started_at,finished_at) VALUES('backup','backup','succeeded','complete',now()-$1*interval '1 day',now()-$1*interval '1 day')")
            .bind(days as f64)
            .execute(&pool)
            .await
            .unwrap();
    }
    let store = PgJobRuns::new(pool.clone());
    store
        .record(run(
            "event_retention",
            JobOutcome::Failed,
            "unavailable",
            now,
        ))
        .await
        .unwrap();
    let rows: Vec<(String, String, String, String, i64, i64)> = sqlx::query_as(
        "SELECT job,step,outcome,result_code,floor(EXTRACT(EPOCH FROM started_at))::bigint,
                floor(EXTRACT(EPOCH FROM finished_at))::bigint
         FROM ops_job_runs ORDER BY finished_at",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(rows.len(), 2, "the expired row went with the new one");
    assert_eq!(rows[0].0, "backup");
    assert_eq!(
        rows[1],
        (
            "retention".into(),
            "event_retention".into(),
            "failed".into(),
            "unavailable".into(),
            now - 2,
            now
        )
    );
    // The table refuses what the code never sends.
    let too_long = JobRun {
        started_at: now - 90_000,
        ..run("event_retention", JobOutcome::Succeeded, "complete", now)
    };
    for bad in [
        run("Event Retention", JobOutcome::Succeeded, "complete", now),
        run(
            "event_retention",
            JobOutcome::Succeeded,
            "/var/backups",
            now,
        ),
        too_long,
    ] {
        assert_eq!(store.record(bad).await, Err(JobRunUnavailable));
    }
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM ops_job_runs")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(count, 2);
    close_auth_pool(pool).await;
}
