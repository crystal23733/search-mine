use super::{Failure, Input, Shared, browser::Caller};
use crate::{application::RequestKind, domain::AdminError, ports::AuditQuery};
use axum::{
    Json,
    extract::{Path, Query, State, rejection::QueryRejection},
    http::StatusCode,
};
use liar_admin_protocol::{
    AuditOutcome, AuditPage, ChangeRole, CreateInvitation, DisableOperator, InvitationView,
    OperatorView,
};
use liar_ops_protocol::Permission;
use serde::Deserialize;
use uuid::Uuid;

pub(super) async fn operators(
    State(app): Shared,
    caller: Caller,
) -> Result<Json<Vec<OperatorView>>, Failure> {
    app.admit(&caller, Permission::ReadOperators, RequestKind::Query)
        .await?;
    Ok(Json(app.store.operators().await?))
}

pub(super) async fn invite(
    State(app): Shared,
    caller: Caller,
    Input(body): Input<CreateInvitation>,
) -> Result<Json<InvitationView>, Failure> {
    let (session, at) = app
        .admit(&caller, Permission::ManageOperators, RequestKind::Command)
        .await?;
    Ok(Json(
        app.administration
            .invite(&session, body.role, body.returning_operator_id, at)
            .await?,
    ))
}

pub(super) async fn change_role(
    State(app): Shared,
    caller: Caller,
    Path(id): Path<Uuid>,
    Input(body): Input<ChangeRole>,
) -> Result<StatusCode, Failure> {
    let (session, at) = app
        .admit(&caller, Permission::ManageOperators, RequestKind::Command)
        .await?;
    app.store
        .change_role(session.operator_id, id, body.role, body.revision, at)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

pub(super) async fn disable(
    State(app): Shared,
    caller: Caller,
    Path(id): Path<Uuid>,
    Input(body): Input<DisableOperator>,
) -> Result<StatusCode, Failure> {
    let (session, at) = app
        .admit(&caller, Permission::ManageOperators, RequestKind::Command)
        .await?;
    app.store
        .disable(session.operator_id, id, body.revision, at)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct AuditFilter {
    before: Option<Uuid>,
    operator: Option<Uuid>,
    action: Option<String>,
    outcome: Option<AuditOutcome>,
    from: Option<i64>,
    until: Option<i64>,
}

pub(super) async fn audit(
    State(app): Shared,
    caller: Caller,
    filter: Result<Query<AuditFilter>, QueryRejection>,
) -> Result<Json<AuditPage>, Failure> {
    let (session, _) = app
        .admit(&caller, Permission::ReadOwnAudit, RequestKind::Query)
        .await?;
    let Query(filter) = filter.map_err(|_| AdminError::Invalid)?;
    if filter
        .action
        .as_ref()
        .is_some_and(|action| action.len() > 64)
    {
        return Err(AdminError::Invalid.into());
    }
    let query = AuditQuery {
        before: filter.before,
        operator: filter.operator,
        action: filter.action,
        outcome: filter.outcome,
        from: filter.from,
        until: filter.until,
    };
    Ok(Json(app.administration.audit(&session, query).await?))
}
