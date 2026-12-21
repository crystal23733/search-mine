use super::{PgStore, db};
use crate::{
    domain::{AdminError, AuditRecord},
    ports::{AuditQuery, AuditStore, PortFuture},
};
use liar_admin_protocol::{AuditEventView, AuditOutcome};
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
        "INSERT INTO ops_admin.operator_audit_events(id,occurred_at,operator_id,request_id,action,target_kind,target_ref,outcome,reason_code,detail) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,$10)",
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
