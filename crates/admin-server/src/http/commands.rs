use super::{Failure, Input, Shared, browser::Caller};
use crate::{application::RequestKind, domain::entry_permission};
use axum::{Json, extract::State};
use liar_admin_protocol::{CommandOutcome, CommandSubmission};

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
