use super::{Failure, Input, Shared, browser::Caller};
use crate::{application::RequestKind, domain::entry_permission};
use axum::{Json, extract::State};
use liar_admin_protocol::{AuditReconciliation, CommandOutcome, CommandSubmission};
use liar_ops_protocol::Permission;

/// Never retried by the console: the same key is sent again only when the operator asks.
pub(super) async fn submit(
    State(app): Shared,
    caller: Caller,
    Input(body): Input<CommandSubmission>,
) -> Result<Json<CommandOutcome>, Failure> {
    let permission = entry_permission(&body.command);
    let (session, at) = app.admit(&caller, permission, RequestKind::Command).await?;
    Ok(Json(app.commands.run(&app.gate, &session, body, at).await?))
}

/// Reading the audit is not itself audited; owners open this weekly.
pub(super) async fn reconciliation(
    State(app): Shared,
    caller: Caller,
) -> Result<Json<AuditReconciliation>, Failure> {
    let (_, at) = app
        .admit(&caller, Permission::ReadAllAudit, RequestKind::Query)
        .await?;
    Ok(Json(app.commands.reconciliation(at.now).await?))
}
