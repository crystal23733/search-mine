use super::{
    App, Failure, Input, Shared,
    browser::{Caller, clear_flow, clear_session, flow_cookie, session_cookie},
};
use crate::{
    application::{CallbackResult, RequestKind},
    domain::{AdminError, SecretToken, reauth_until},
};
use axum::{
    Json,
    extract::{Path, Query, State},
    http::{StatusCode, header},
    response::{AppendHeaders, IntoResponse, Response},
};
use liar_admin_protocol::{
    AddPasskey, AuthorizationView, EnrollOperator, OwnSessionView, PasskeyAssertion,
    PasskeyOptions, PasskeyView, RedeemInvitation, SessionView,
};
use liar_ops_protocol::Permission;
use serde::Deserialize;
use uuid::Uuid;

async fn begin(app: &App, caller: &Caller, code: Option<&str>) -> Result<Response, Failure> {
    let at = app.gate.at();
    app.gate.admit_sign_in(&caller.source, at).await?;
    let started = app.access.start(code, at).await?;
    Ok((
        AppendHeaders([flow_cookie(&started.browser)]),
        Json(AuthorizationView {
            authorization_url: started.authorization_url,
        }),
    )
        .into_response())
}

pub(super) async fn start(State(app): Shared, caller: Caller) -> Result<Response, Failure> {
    begin(&app, &caller, None).await
}

pub(super) async fn redeem(
    State(app): Shared,
    caller: Caller,
    Input(body): Input<RedeemInvitation>,
) -> Result<Response, Failure> {
    begin(&app, &caller, Some(&body.code)).await
}

#[derive(Deserialize)]
pub(super) struct Callback {
    code: Option<String>,
    state: Option<String>,
}

pub(super) async fn callback(
    State(app): Shared,
    caller: Caller,
    query: Result<Query<Callback>, axum::extract::rejection::QueryRejection>,
) -> Response {
    let query = query.map_or(
        Callback {
            code: None,
            state: None,
        },
        |Query(query)| query,
    );
    let code = query.code.as_deref().filter(|code| code.len() <= 4096);
    let result = app
        .access
        .callback(
            caller.flow.as_ref(),
            query.state.as_deref(),
            code,
            app.gate.at(),
        )
        .await
        .unwrap_or(CallbackResult::Unavailable);
    let name = match result {
        CallbackResult::Passkey => "passkey",
        CallbackResult::Enroll => "enroll",
        CallbackResult::Denied => "denied",
        CallbackResult::Cancelled => "cancelled",
        CallbackResult::Expired => "expired",
        CallbackResult::Unavailable => "unavailable",
    };
    let location = format!("{}/login?result={name}", app.config.origin);
    let redirect = (StatusCode::SEE_OTHER, [(header::LOCATION, location)]);
    match result {
        CallbackResult::Passkey | CallbackResult::Enroll => redirect.into_response(),
        _ => (AppendHeaders([clear_flow()]), redirect).into_response(),
    }
}

fn flow(caller: &Caller) -> Result<&SecretToken, Failure> {
    caller
        .flow
        .as_ref()
        .ok_or(Failure(AdminError::PasskeyRejected))
}
fn signed_in(token: &SecretToken) -> Response {
    (
        StatusCode::NO_CONTENT,
        AppendHeaders([session_cookie(token), clear_flow()]),
    )
        .into_response()
}

pub(super) async fn assertion_options(
    State(app): Shared,
    caller: Caller,
) -> Result<Json<PasskeyOptions>, Failure> {
    let options = app
        .access
        .assertion_options(flow(&caller)?, app.gate.at())
        .await?;
    Ok(Json(PasskeyOptions { options }))
}

pub(super) async fn sign_in(
    State(app): Shared,
    caller: Caller,
    Input(body): Input<PasskeyAssertion>,
) -> Result<Response, Failure> {
    let token = app
        .access
        .sign_in(flow(&caller)?, body.credential, app.gate.at())
        .await?;
    Ok(signed_in(&token))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Name {
    display_name: String,
}

pub(super) async fn enrollment_options(
    State(app): Shared,
    caller: Caller,
    Input(body): Input<Name>,
) -> Result<Json<PasskeyOptions>, Failure> {
    let options = app
        .access
        .enrollment_options(flow(&caller)?, &body.display_name, app.gate.at())
        .await?;
    Ok(Json(PasskeyOptions { options }))
}

pub(super) async fn enroll(
    State(app): Shared,
    caller: Caller,
    Input(body): Input<EnrollOperator>,
) -> Result<Response, Failure> {
    let token = app
        .access
        .enroll(
            flow(&caller)?,
            &body.display_name,
            &body.passkey_label,
            body.credential,
            app.gate.at(),
        )
        .await?;
    Ok(signed_in(&token))
}

pub(super) async fn session(
    State(app): Shared,
    caller: Caller,
) -> Result<Json<SessionView>, Failure> {
    let (session, at) = app
        .admit(&caller, Permission::ReadOwnAccess, RequestKind::Query)
        .await?;
    Ok(Json(SessionView {
        environment: app.config.environment,
        operator_id: session.operator_id,
        session_id: session.id,
        display_name: session.display_name,
        role: session.role,
        permissions: session.role.permissions(),
        now: at.now,
        idle_expires_at: session.times.idle_expires_at,
        absolute_expires_at: session.times.absolute_expires_at,
        reauth_until: reauth_until(session.last_reauth_at, at.now),
    }))
}

/// Signing out is never limited, and clears the cookie even if the session is already gone.
pub(super) async fn sign_out(State(app): Shared, caller: Caller) -> Result<Response, Failure> {
    let at = app.gate.at();
    if let Some(token) = &caller.session
        && let Some(session) = app.store.resolve(token.hash(), at.now, false).await?
    {
        app.store.revoke(&session, session.id, at).await?;
    }
    Ok((StatusCode::NO_CONTENT, AppendHeaders([clear_session()])).into_response())
}

pub(super) async fn reauth_options(
    State(app): Shared,
    caller: Caller,
) -> Result<Json<PasskeyOptions>, Failure> {
    let (session, at) = app
        .admit(&caller, Permission::ReadOwnAccess, RequestKind::Query)
        .await?;
    let options = app.access.reauth_options(&session, at).await?;
    Ok(Json(PasskeyOptions { options }))
}

pub(super) async fn reauthenticate(
    State(app): Shared,
    caller: Caller,
    Input(body): Input<PasskeyAssertion>,
) -> Result<StatusCode, Failure> {
    let (session, at) = app
        .admit(&caller, Permission::ReadOwnAccess, RequestKind::Query)
        .await?;
    app.access
        .reauthenticate(&session, body.credential, at)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

pub(super) async fn passkeys(
    State(app): Shared,
    caller: Caller,
) -> Result<Json<Vec<PasskeyView>>, Failure> {
    let (session, _) = app
        .admit(&caller, Permission::ReadOwnAccess, RequestKind::Query)
        .await?;
    Ok(Json(app.store.passkeys(session.operator_id).await?))
}

pub(super) async fn passkey_options(
    State(app): Shared,
    caller: Caller,
) -> Result<Json<PasskeyOptions>, Failure> {
    let (session, at) = app
        .admit(&caller, Permission::ManageOwnPasskeys, RequestKind::Query)
        .await?;
    let options = app.access.passkey_options(&session, at).await?;
    Ok(Json(PasskeyOptions { options }))
}

pub(super) async fn add_passkey(
    State(app): Shared,
    caller: Caller,
    Input(body): Input<AddPasskey>,
) -> Result<StatusCode, Failure> {
    let (session, at) = app
        .admit(&caller, Permission::ManageOwnPasskeys, RequestKind::Command)
        .await?;
    app.access
        .add_passkey(&session, &body.label, body.credential, at)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

pub(super) async fn remove_passkey(
    State(app): Shared,
    caller: Caller,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, Failure> {
    let (session, at) = app
        .admit(&caller, Permission::ManageOwnPasskeys, RequestKind::Command)
        .await?;
    app.store
        .remove_passkey(session.operator_id, id, at)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

pub(super) async fn sessions(
    State(app): Shared,
    caller: Caller,
) -> Result<Json<Vec<OwnSessionView>>, Failure> {
    let (session, at) = app
        .admit(&caller, Permission::ReadOwnAccess, RequestKind::Query)
        .await?;
    Ok(Json(app.store.sessions(&session, at.now).await?))
}

pub(super) async fn revoke_session(
    State(app): Shared,
    caller: Caller,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, Failure> {
    let (session, at) = app
        .admit(&caller, Permission::ManageOwnSessions, RequestKind::Command)
        .await?;
    app.store.revoke(&session, id, at).await?;
    Ok(StatusCode::NO_CONTENT)
}
