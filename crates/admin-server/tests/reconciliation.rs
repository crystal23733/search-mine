//! TS55①, KR2: every command the game server applied has a succeeded audit, checked weekly.
mod support;
use serde_json::{Value, json};
use sqlx::PgPool;
use support::*;
use uuid::Uuid;

/// A receipt the game server wrote `seconds` ago, as the command store does.
async fn receipt(root: &PgPool, kind: &str, seconds: i64) -> Uuid {
    let key = Uuid::new_v4();
    sqlx::query("INSERT INTO ops_command_receipts(command_key,command_kind,request_digest,operator_id,result_code,result_ref,accepted_at) VALUES($1,$2,decode(repeat('ab',32),'hex'),gen_random_uuid(),'applied',gen_random_uuid(),now()-$3*interval '1 second')")
        .bind(key)
        .bind(kind)
        .bind(seconds as f64)
        .execute(root)
        .await
        .unwrap();
    key
}

async fn audit(root: &PgPool, key: Uuid, outcome: &str) {
    sqlx::query("INSERT INTO ops_admin.operator_audit_events(id,occurred_at,request_id,action,outcome,command_key) VALUES(gen_random_uuid(),floor(EXTRACT(EPOCH FROM now()))::bigint,gen_random_uuid(),'sanction.issue',$2,$1)")
        .bind(key)
        .bind(outcome)
        .execute(root)
        .await
        .unwrap();
}

fn keys(body: &Value) -> Vec<String> {
    let mut keys: Vec<String> = body.as_object().unwrap().keys().cloned().collect();
    keys.sort();
    keys
}

const DAY: i64 = 86_400;

#[tokio::test]
#[ignore = "requires real PostgreSQL; executed in database CI"]
async fn each_receipt_of_the_week_is_matched_with_a_succeeded_audit_of_the_same_key() {
    let harness = Harness::new().await;
    let root = &harness.root;
    let mut owner = harness.owner().await;
    let mut moderator = harness.member(&mut owner, "moderator").await;

    // Nothing to compare is not a hundred percent. No recovery row is set up: the receipts are
    // about commands, not players, so a recovery check does not hide them.
    let empty = owner.get("/api/audit/reconciliation").await.ok();
    assert_eq!(
        keys(&empty),
        ["audited", "from", "missing", "now", "receipts", "until"]
    );
    assert_eq!(
        (&empty["receipts"], &empty["audited"], &empty["missing"]),
        (&json!(0), &json!(0), &json!([]))
    );
    // The week the game server keeps receipts, less the minute a result may still be on its way.
    let (from, until) = (
        empty["from"].as_i64().unwrap(),
        empty["until"].as_i64().unwrap(),
    );
    assert_eq!(until - from, 7 * DAY - 60);

    let audited = receipt(root, "sanction_issue", 3_600).await;
    audit(root, audited, "requested").await;
    audit(root, audited, "succeeded").await;
    // Sent again with the same key: one command, however many rows it left.
    let resent = receipt(root, "notice_publish", 7_200).await;
    audit(root, resent, "succeeded").await;
    audit(root, resent, "succeeded").await;
    let unsettled = receipt(root, "switch_set", 3 * 3_600).await;
    audit(root, unsettled, "requested").await;
    let refused = receipt(root, "report_resolve", 4 * 3_600).await;
    audit(root, refused, "requested").await;
    audit(root, refused, "failed").await;
    let silent = receipt(root, "match_void", 5 * DAY).await;
    // Too young to count, and older than the week the game server keeps.
    receipt(root, "room_close", 30).await;
    receipt(root, "sanction_issue", 8 * DAY).await;

    let body = owner.get("/api/audit/reconciliation").await.ok();
    assert_eq!(
        (&body["receipts"], &body["audited"]),
        (&json!(5), &json!(2))
    );
    let missing = body["missing"].as_array().unwrap();
    assert_eq!(
        missing
            .iter()
            .map(|row| (
                row["command_key"].as_str().unwrap().to_owned(),
                row["command_kind"].as_str().unwrap().to_owned()
            ))
            .collect::<Vec<_>>(),
        [
            (silent, "match_void"),
            (refused, "report_resolve"),
            (unsettled, "switch_set")
        ]
        .map(|(key, kind)| (key.to_string(), kind.to_owned()))
    );
    // Only what the comparison needs: no operator, request digest or result reference.
    assert_eq!(
        keys(&missing[0]),
        ["accepted_at", "command_key", "command_kind"]
    );
    let accepted = missing[0]["accepted_at"].as_i64().unwrap();
    assert!((body["until"].as_i64().unwrap() + 60 - 5 * DAY - accepted).abs() <= 2);

    moderator
        .get("/api/audit/reconciliation")
        .await
        .error(403, "forbidden");
    harness
        .browser()
        .get("/api/audit/reconciliation")
        .await
        .error(401, "unauthenticated");
    harness.close().await;
}

#[tokio::test]
#[ignore = "requires real PostgreSQL; executed in database CI"]
async fn the_read_role_sees_receipts_without_who_sent_them_or_what_they_named() {
    let harness = Harness::new().await;
    receipt(&harness.root, "sanction_issue", 60).await;
    let mut tx = harness.root.begin().await.unwrap();
    sqlx::query("SET LOCAL ROLE liar_admin_read")
        .execute(&mut *tx)
        .await
        .unwrap();
    let columns: Vec<String> = sqlx::query_scalar("SELECT column_name::text FROM information_schema.columns WHERE table_schema='ops_read' AND table_name='command_receipts' ORDER BY ordinal_position")
        .fetch_all(&mut *tx)
        .await
        .unwrap();
    assert_eq!(
        columns,
        ["command_key", "command_kind", "result_code", "accepted_at"]
    );
    let rows: i64 = sqlx::query_scalar("SELECT count(*) FROM ops_read.command_receipts")
        .fetch_one(&mut *tx)
        .await
        .unwrap();
    assert_eq!(rows, 1);
    drop(tx);
    harness.close().await;
}
