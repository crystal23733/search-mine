use super::{Failure, Input, Shared, browser::Caller};
use crate::application::RequestKind;
use axum::{Json, extract::State};
use liar_admin_protocol::{CommandOutcome, CommandSubmission};
use liar_ops_protocol::Permission;

/// Never retried by the console: the same key is sent again only when the operator asks.
pub(super) async fn submit(
    State(app): Shared,
    caller: Caller,
    Input(body): Input<CommandSubmission>,
) -> Result<Json<CommandOutcome>, Failure> {
    let (session, at) = app
        .admit(&caller, Permission::IssueSanctions, RequestKind::Command)
        .await?;
    Ok(Json(app.commands.run(&app.gate, &session, body, at).await?))
}
