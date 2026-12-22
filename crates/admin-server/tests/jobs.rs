//! TS48: how the scheduled jobs ended, as the game's serving role recorded it.
mod support;
use serde_json::{Value, json};
use sqlx::PgPool;
use support::*;

/// Written the way the game server and the host jobs write: as `liar_app`, with its grants.
async fn record(root: &PgPool, job: &str, step: &str, outcome: &str, code: &str, age: i64) {
    let mut tx = root.begin().await.unwrap();
    sqlx::query("SET LOCAL ROLE liar_app")
        .execute(&mut *tx)
        .await
        .unwrap();
    sqlx::query("WITH expired AS (DELETE FROM ops_job_runs WHERE id IN (SELECT id FROM ops_job_runs WHERE finished_at < now() - interval '7776000 seconds' ORDER BY finished_at LIMIT 100)) INSERT INTO ops_job_runs(job,step,outcome,result_code,started_at,finished_at) VALUES($1,$2,$3,$4,now()-($5+2)*interval '1 second',now()-$5*interval '1 second')")
        .bind(job)
        .bind(step)
        .bind(outcome)
        .bind(code)
        .bind(age as f64)
        .execute(&mut *tx)
        .await
        .unwrap();
    tx.commit().await.unwrap();
}

async fn jobs(harness: &Harness, browser: &mut Browser) -> Value {
    harness.clock.advance(1);
    browser.get("/api/jobs").await.ok()
}

#[tokio::test]
#[ignore = "requires real PostgreSQL; executed in database CI"]
async fn each_job_shows_its_last_success_last_failure_and_recent_runs() {
    let harness = Harness::new().await;
    let mut owner = harness.owner().await;
    let audited = || async {
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM ops_admin.operator_audit_events")
            .fetch_one(&harness.root)
            .await
            .unwrap()
    };
    let before = audited().await;
    // This database never finished a recovery, so player data is closed; jobs are not.
    // Nothing ever ran: four empty entries, not an error and not a failure.
    let empty = jobs(&harness, &mut owner).await;
    assert_eq!(
        empty["jobs"]
            .as_array()
            .unwrap()
            .iter()
            .map(|job| (
                job["job"].as_str().unwrap(),
                &job["last_succeeded"],
                &job["last_failed"],
                job["recent"].as_array().unwrap().len()
            ))
            .collect::<Vec<_>>(),
        [
            ("backup", &json!(null), &json!(null), 0),
            ("ledger", &json!(null), &json!(null), 0),
            ("retention", &json!(null), &json!(null), 0),
            ("metrics", &json!(null), &json!(null), 0),
        ]
    );

    record(
        &harness.root,
        "backup",
        "backup",
        "succeeded",
        "complete",
        3_600,
    )
    .await;
    record(
        &harness.root,
        "backup",
        "backup_prune",
        "failed",
        "timeout",
        3_500,
    )
    .await;
    record(
        &harness.root,
        "metrics",
        "aggregation",
        "failed",
        "unavailable",
        40 * 3_600,
    )
    .await;
    for hour in 0..24 {
        record(
            &harness.root,
            "metrics",
            "aggregation",
            "succeeded",
            "complete",
            hour * 3_600,
        )
        .await;
    }
    // Past ninety days: hidden at once, and removed by the next recording.
    sqlx::query("INSERT INTO ops_job_runs(job,step,outcome,result_code,started_at,finished_at) VALUES('ledger','ledger_capture','failed','failed',now()-interval '91 days',now()-interval '91 days')")
        .execute(&harness.root)
        .await
        .unwrap();
    let view = jobs(&harness, &mut owner).await;
    let status = |name: &str| status_of(&view, name);
    let backup = status("backup");
    assert_eq!(backup["last_succeeded"]["step"], "backup");
    assert_eq!(
        (
            &backup["last_failed"]["step"],
            &backup["last_failed"]["result_code"]
        ),
        (&json!("backup_prune"), &json!("timeout"))
    );
    assert_eq!(
        backup["recent"][0]
            .as_object()
            .unwrap()
            .keys()
            .collect::<Vec<_>>(),
        [
            "finished_at",
            "job",
            "outcome",
            "result_code",
            "started_at",
            "step"
        ],
        "codes and times, nothing else"
    );
    let finished = backup["last_failed"]["finished_at"].as_i64().unwrap();
    assert_eq!(
        backup["last_failed"]["started_at"].as_i64().unwrap(),
        finished - 2
    );
    let metrics = status("metrics");
    assert_eq!(metrics["recent"].as_array().unwrap().len(), 20);
    assert_eq!(
        metrics["last_failed"]["result_code"], "unavailable",
        "a failure older than the newest twenty runs is still shown"
    );
    assert_eq!(status("ledger")["last_failed"], json!(null));
    assert_eq!(status("retention")["recent"], json!([]));
    record(
        &harness.root,
        "retention",
        "event_retention",
        "succeeded",
        "complete",
        0,
    )
    .await;
    let left: i64 = sqlx::query_scalar("SELECT count(*) FROM ops_job_runs WHERE job='ledger'")
        .fetch_one(&harness.root)
        .await
        .unwrap();
    assert_eq!(left, 0);
    assert_eq!(
        status_of(&jobs(&harness, &mut owner).await, "retention")["last_succeeded"]["step"],
        "event_retention"
    );
    // About the service, not about anyone: reading it is never audited.
    assert_eq!(audited().await, before);
    harness.close().await;
}

fn status_of(view: &Value, name: &str) -> Value {
    view["jobs"]
        .as_array()
        .unwrap()
        .iter()
        .find(|job| job["job"] == name)
        .unwrap()
        .clone()
}

#[tokio::test]
#[ignore = "requires real PostgreSQL; executed in database CI"]
async fn the_serving_role_adds_and_expires_rows_but_cannot_change_or_read_them() {
    let harness = Harness::new().await;
    record(
        &harness.root,
        "backup",
        "backup",
        "succeeded",
        "complete",
        0,
    )
    .await;
    for statement in [
        "UPDATE ops_job_runs SET outcome='failed'",
        "SELECT result_code FROM ops_job_runs",
        "TRUNCATE ops_job_runs",
    ] {
        let mut tx = harness.root.begin().await.unwrap();
        sqlx::query("SET LOCAL ROLE liar_app")
            .execute(&mut *tx)
            .await
            .unwrap();
        let error = sqlx::query(statement).execute(&mut *tx).await.unwrap_err();
        assert!(
            error.to_string().contains("permission denied"),
            "{statement}"
        );
    }
    // The operators' read role sees the view and not the table.
    let mut tx = harness.root.begin().await.unwrap();
    sqlx::query("SET LOCAL ROLE liar_admin_read")
        .execute(&mut *tx)
        .await
        .unwrap();
    let seen: i64 = sqlx::query_scalar("SELECT count(*) FROM ops_read.job_runs")
        .fetch_one(&mut *tx)
        .await
        .unwrap();
    assert_eq!(seen, 1);
    let error = sqlx::query("SELECT count(*) FROM public.ops_job_runs")
        .execute(&mut *tx)
        .await
        .unwrap_err();
    assert!(error.to_string().contains("permission denied"));
    drop(tx);
    harness.close().await;
}
