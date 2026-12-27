//! TS55 extension (#340, ADR0116): audit rows and the passkeys of operators disabled over a
//! year ago are removed by the operator service, which still cannot touch younger audit rows.
mod support;
use liar_admin_server::{
    domain::AdminError,
    ports::{Purged, RetentionStore},
};
use sqlx::PgPool;
use support::*;
use uuid::Uuid;

/// `offset` is added to the database's clock, so a negative one is in the past.
async fn audit_row(root: &PgPool, offset: &str) -> Uuid {
    let id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO ops_admin.operator_audit_events(id,occurred_at,request_id,action,outcome)
         VALUES($1, extract(epoch FROM now() + $2::interval)::bigint, $3, 'session.sign_in', 'succeeded')",
    )
    .bind(id)
    .bind(offset)
    .bind(Uuid::new_v4())
    .execute(root)
    .await
    .unwrap();
    id
}

/// An operator with one passkey; `disabled` is how long ago they lost access, if they did.
async fn operator(root: &PgPool, disabled: Option<&str>) -> (Uuid, Uuid) {
    let (operator, passkey) = (Uuid::new_v4(), Uuid::new_v4());
    sqlx::query(
        "INSERT INTO ops_admin.operators(id,display_name,role,status,created_at,disabled_at)
         SELECT $1, 'operator', 'viewer', CASE WHEN at IS NULL THEN 'active' ELSE 'disabled' END,
                extract(epoch FROM now() - interval '3 years')::bigint, at
         FROM (SELECT extract(epoch FROM now() - $2::interval)::bigint AS at) disabled",
    )
    .bind(operator)
    .bind(disabled)
    .execute(root)
    .await
    .unwrap();
    passkey_for(root, operator, passkey).await;
    (operator, passkey)
}

async fn passkey_for(root: &PgPool, operator: Uuid, passkey: Uuid) {
    sqlx::query(
        "INSERT INTO ops_admin.operator_passkeys(id,operator_id,credential_id,credential,label,created_at)
         VALUES($1,$2,$3,'{}','key',extract(epoch FROM now() - interval '3 years')::bigint)",
    )
    .bind(passkey)
    .bind(operator)
    .bind(passkey.as_bytes().to_vec())
    .execute(root)
    .await
    .unwrap();
}

async fn exists(root: &PgPool, table: &str, id: Uuid) -> bool {
    sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
        "SELECT EXISTS (SELECT 1 FROM ops_admin.{table} WHERE id=$1)"
    )))
    .bind(id)
    .fetch_one(root)
    .await
    .unwrap()
}

#[tokio::test]
#[ignore = "requires real PostgreSQL; executed in database CI"]
async fn only_audit_rows_and_disabled_passkeys_past_a_year_are_removed() {
    let harness = Harness::new().await;
    let root = &harness.root;
    let old = audit_row(root, "-1 year -1 day").await;
    let young = audit_row(root, "-1 year +1 day").await;
    let (gone, gone_key) = operator(root, Some("1 year 1 day")).await;
    let (_, recent_key) = operator(root, Some("1 year -1 day")).await;
    let (_, active_key) = operator(root, None).await;

    let purged = harness.store.purge_expired(1000).await.unwrap();

    assert_eq!(
        purged,
        Purged {
            audit: 1,
            passkeys: 1
        }
    );
    assert!(!exists(root, "operator_audit_events", old).await);
    assert!(exists(root, "operator_audit_events", young).await);
    assert!(!exists(root, "operator_passkeys", gone_key).await);
    assert!(exists(root, "operator_passkeys", recent_key).await);
    assert!(exists(root, "operator_passkeys", active_key).await);
    // The operator stays, so the audit can still say who did what.
    assert!(exists(root, "operators", gone).await);
    assert_eq!(
        harness.store.purge_expired(1000).await.unwrap(),
        Purged {
            audit: 0,
            passkeys: 0
        }
    );
    harness.close().await;
}

#[tokio::test]
#[ignore = "requires real PostgreSQL; executed in database CI"]
async fn each_pass_removes_at_most_its_batch_oldest_first() {
    let harness = Harness::new().await;
    let root = &harness.root;
    let mut audit = Vec::new();
    for days in [5, 4, 3, 2, 1] {
        audit.push(audit_row(root, &format!("-1 year -{days} days")).await);
    }
    let mut keys = Vec::new();
    for days in [3, 2, 1] {
        keys.push(operator(root, Some(&format!("1 year {days} days"))).await.1);
    }

    let first = harness.store.purge_expired(2).await.unwrap();
    assert_eq!(
        first,
        Purged {
            audit: 2,
            passkeys: 2
        }
    );
    for (index, id) in audit.iter().enumerate() {
        assert_eq!(
            exists(root, "operator_audit_events", *id).await,
            index >= 2,
            "audit row {index}"
        );
    }
    for (index, id) in keys.iter().enumerate() {
        assert_eq!(
            exists(root, "operator_passkeys", *id).await,
            index >= 2,
            "passkey {index}"
        );
    }
    assert_eq!(
        harness.store.purge_expired(2).await.unwrap(),
        Purged {
            audit: 2,
            passkeys: 1
        }
    );
    assert_eq!(
        harness.store.purge_expired(2).await.unwrap(),
        Purged {
            audit: 1,
            passkeys: 0
        }
    );
    for batch in [0, 1001] {
        assert_eq!(
            harness.store.purge_expired(batch).await,
            Err(AdminError::Invalid),
            "{batch}"
        );
    }
    harness.close().await;
}

#[tokio::test]
#[ignore = "requires real PostgreSQL; executed in database CI"]
async fn only_the_operator_service_runs_the_audit_purge_and_only_within_its_bounds() {
    let harness = Harness::new().await;
    let young = audit_row(&harness.root, "-1 day").await;
    let state = |error: sqlx::Error| {
        error
            .as_database_error()
            .and_then(|error| error.code().map(|code| code.to_string()))
    };
    for (role, statement, expected) in [
        (
            "liar_admin_read",
            "SELECT ops_admin.purge_expired_audit(10)",
            "42501",
        ),
        (
            "liar_app",
            "SELECT ops_admin.purge_expired_audit(10)",
            "42501",
        ),
        (
            "liar_admin_auth",
            "SELECT ops_admin.purge_expired_audit(0)",
            "22023",
        ),
        (
            "liar_admin_auth",
            "SELECT ops_admin.purge_expired_audit(1001)",
            "22023",
        ),
        (
            "liar_admin_auth",
            "SELECT ops_admin.purge_expired_audit(NULL)",
            "22023",
        ),
        (
            "liar_admin_auth",
            "CREATE OR REPLACE FUNCTION ops_admin.purge_expired_audit(batch integer) RETURNS integer LANGUAGE sql AS 'SELECT 0'",
            "42501",
        ),
    ] {
        let mut tx = harness.root.begin().await.unwrap();
        sqlx::query(sqlx::AssertSqlSafe(format!("SET LOCAL ROLE {role}")))
            .execute(&mut *tx)
            .await
            .unwrap();
        let error = sqlx::query(statement).execute(&mut *tx).await.unwrap_err();
        assert_eq!(
            state(error).as_deref(),
            Some(expected),
            "{role}: {statement}"
        );
    }
    // Runs as its owner with a fixed search path, so a caller's objects cannot stand in.
    let (definer, config): (bool, Vec<String>) = sqlx::query_as(
        "SELECT prosecdef, proconfig FROM pg_proc WHERE oid='ops_admin.purge_expired_audit(integer)'::regprocedure",
    )
    .fetch_one(&harness.root)
    .await
    .unwrap();
    assert!(definer);
    assert_eq!(config, ["search_path=pg_catalog, pg_temp"]);
    assert!(exists(&harness.root, "operator_audit_events", young).await);
    harness.close().await;
}
