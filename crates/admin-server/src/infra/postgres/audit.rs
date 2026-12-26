use super::{PgStore, db};
use crate::{
    domain::{AdminError, AuditDetail, AuditRecord, AuditTarget},
    ports::{AuditQuery, AuditStore, PortFuture},
};
use liar_admin_protocol::{AuditAction, AuditEventView, AuditOutcome};
use serde_json::Value;
use sqlx::{PgConnection, Row, postgres::PgRow};
use uuid::Uuid;

const fn outcome_name(outcome: AuditOutcome) -> &'static str {
    match outcome {
        AuditOutcome::Requested => "requested",
        AuditOutcome::Succeeded => "succeeded",
        AuditOutcome::Failed => "failed",
        AuditOutcome::Denied => "denied",
    }
}

pub(super) async fn write(
    connection: &mut PgConnection,
    record: &AuditRecord,
    now: i64,
) -> Result<(), AdminError> {
    let target = record.target.as_ref().map(|target| target.parts());
    sqlx::query(
        "INSERT INTO ops_admin.operator_audit_events(id,occurred_at,operator_id,request_id,action,target_kind,target_ref,outcome,reason_code,detail,command_key) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11)",
    )
    .bind(Uuid::now_v7())
    .bind(now)
    .bind(record.operator_id)
    .bind(record.request_id)
    .bind(record.action.as_str())
    .bind(target.as_ref().map(|(kind, _)| *kind))
    .bind(target.as_ref().map(|(_, reference)| reference))
    .bind(outcome_name(record.outcome))
    .bind(record.reason)
    .bind(record.detail.json())
    .bind(record.command_key)
    .execute(connection)
    .await
    .map(|_| ())
    .map_err(db)
}

impl AuditStore for PgStore {
    fn append(&self, record: AuditRecord, now: i64) -> PortFuture<'_, ()> {
        Box::pin(async move {
            let mut connection = self.pool.acquire().await.map_err(db)?;
            write(&mut connection, &record, now).await
        })
    }

    fn page(&self, query: AuditQuery, limit: i64) -> PortFuture<'_, Vec<AuditEventView>> {
        Box::pin(async move {
            let rows = sqlx::query(
                "SELECT e.id,e.occurred_at,e.operator_id,o.display_name,e.action,e.target_kind,e.target_ref,e.outcome,e.reason_code,e.detail
                 FROM ops_admin.operator_audit_events e LEFT JOIN ops_admin.operators o ON o.id=e.operator_id
                 WHERE ($1::uuid IS NULL OR e.id<$1) AND ($2::uuid IS NULL OR e.operator_id=$2)
                   AND ($3::text IS NULL OR e.action=$3) AND ($4::text IS NULL OR e.outcome=$4)
                   AND ($5::bigint IS NULL OR e.occurred_at>=$5) AND ($6::bigint IS NULL OR e.occurred_at<$6)
                 ORDER BY e.id DESC LIMIT $7",
            )
            .bind(query.before)
            .bind(query.operator)
            .bind(query.action)
            .bind(query.outcome.map(outcome_name))
            .bind(query.from)
            .bind(query.until)
            .bind(limit)
            .fetch_all(&self.pool)
            .await
            .map_err(db)?;
            rows.iter().map(view).collect()
        })
    }

    fn unsettled(&self, from: i64, until: i64, limit: i64) -> PortFuture<'_, Vec<AuditRecord>> {
        Box::pin(async move {
            // One row per key: a command resent with the same key is one command.
            let rows = sqlx::query(
                "SELECT * FROM (
                   SELECT DISTINCT ON (e.command_key) e.id,e.occurred_at,e.request_id,e.operator_id,e.action,e.target_kind,e.target_ref,e.command_key
                   FROM ops_admin.operator_audit_events e
                   WHERE e.outcome='requested' AND e.command_key IS NOT NULL AND e.occurred_at>=$1 AND e.occurred_at<$2
                     AND NOT EXISTS (SELECT 1 FROM ops_admin.operator_audit_events r
                                     WHERE r.command_key=e.command_key AND r.outcome<>'requested')
                   ORDER BY e.command_key,e.occurred_at,e.id) u
                 ORDER BY occurred_at,id LIMIT $3",
            )
            .bind(from)
            .bind(until)
            .bind(limit)
            .fetch_all(&self.pool)
            .await
            .map_err(db)?;
            Ok(rows.iter().filter_map(requested).collect())
        })
    }

    fn succeeded(&self, keys: Vec<Uuid>) -> PortFuture<'_, Vec<Uuid>> {
        Box::pin(async move {
            sqlx::query_scalar(
                "SELECT DISTINCT command_key FROM ops_admin.operator_audit_events
                 WHERE command_key = ANY($1) AND outcome='succeeded'",
            )
            .bind(keys)
            .fetch_all(&self.pool)
            .await
            .map_err(db)
        })
    }
}

/// A stored command row as it was written; one this version cannot read is left alone.
fn requested(row: &PgRow) -> Option<AuditRecord> {
    let action: String = row.try_get("action").ok()?;
    let action = *AuditAction::ALL
        .iter()
        .find(|known| known.as_str() == action)?;
    let kind: Option<String> = row.try_get("target_kind").ok()?;
    let reference: Option<String> = row.try_get("target_ref").ok()?;
    let target = AuditTarget::command(&kind?, &reference?)?;
    Some(AuditRecord {
        request_id: row.try_get("request_id").ok()?,
        operator_id: row.try_get("operator_id").ok()?,
        action,
        target: Some(target),
        outcome: AuditOutcome::Requested,
        reason: None,
        detail: AuditDetail::None,
        command_key: row.try_get("command_key").ok()?,
    })
}

fn view(row: &PgRow) -> Result<AuditEventView, AdminError> {
    let outcome: String = row.try_get("outcome").map_err(db)?;
    let detail: Value = row.try_get("detail").map_err(db)?;
    Ok(AuditEventView {
        id: row.try_get("id").map_err(db)?,
        occurred_at: row.try_get("occurred_at").map_err(db)?,
        operator_id: row.try_get("operator_id").map_err(db)?,
        operator_name: row.try_get("display_name").map_err(db)?,
        action: row.try_get("action").map_err(db)?,
        target_kind: row.try_get("target_kind").map_err(db)?,
        target_ref: row.try_get("target_ref").map_err(db)?,
        outcome: serde_json::from_value(outcome.into()).map_err(|_| AdminError::Unavailable)?,
        reason_code: row.try_get("reason_code").map_err(db)?,
        detail: match detail {
            Value::Object(detail) => detail,
            _ => return Err(AdminError::Unavailable),
        },
    })
}
