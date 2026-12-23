//! The private operations listener. It answers signed requests only, within tight limits, so
//! no number of operator requests can take time from a game. Commands are served only when
//! the deployment turns them on.
use super::{
    commands::{CommandAccess, CommandRefusal, CommandService},
    live::LiveSource,
};
use crate::auth::AuthClock;
use axum::{
    Json, Router,
    body::{Body, Bytes, to_bytes},
    extract::{Path, Query, Request, State, rejection::QueryRejection},
    http::{HeaderMap, StatusCode, header},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use liar_ops_protocol::{
    commands::{COMMANDS_PATH, CommandRequest, RECEIPT_ROUTE},
    live::{MATCHES_PATH, ROOMS_PATH, SNAPSHOT_PATH},
    signing::{
        ISSUED_AT_HEADER, KEY_HEADER, OpsKeys, Presented, REQUEST_ID_HEADER, Request as Signed,
        SIGNATURE_HEADER,
    },
};
use serde::{Deserialize, Serialize};
use std::{sync::Arc, time::Duration};
use tokio::sync::Semaphore;
use uuid::Uuid;

/// Requests handled at once; more are refused at once instead of waiting.
pub const MAX_CONCURRENT: usize = 4;
pub const REQUEST_LIMIT: Duration = Duration::from_secs(2);
pub const BODY_LIMIT: usize = 8 * 1024;
/// Eight languages of a notice fit here; every other request keeps the smaller limit.
pub const COMMAND_BODY_LIMIT: usize = 16 * 1024;
const BIND_LIMIT: usize = 255;

#[derive(Clone)]
struct Listener {
    source: Arc<dyn LiveSource>,
    keys: Arc<OpsKeys>,
    clock: Arc<dyn AuthClock>,
    slots: Arc<Semaphore>,
}

/// Reads only, as before commands are turned on.
pub fn ops_router(
    source: Arc<dyn LiveSource>,
    keys: Arc<OpsKeys>,
    clock: Arc<dyn AuthClock>,
) -> Router {
    router(source, None, keys, clock)
}

pub fn ops_router_with_commands(
    source: Arc<dyn LiveSource>,
    commands: Arc<CommandService>,
    keys: Arc<OpsKeys>,
    clock: Arc<dyn AuthClock>,
) -> Router {
    router(source, Some(commands), keys, clock)
}

fn router(
    source: Arc<dyn LiveSource>,
    commands: Option<Arc<CommandService>>,
    keys: Arc<OpsKeys>,
    clock: Arc<dyn AuthClock>,
) -> Router {
    let state = Listener {
        source,
        keys,
        clock,
        slots: Arc::new(Semaphore::new(MAX_CONCURRENT)),
    };
    let mut router = Router::new()
        .route(SNAPSHOT_PATH, get(snapshot))
        .route(ROOMS_PATH, get(rooms))
        .route(MATCHES_PATH, get(matches));
    if let Some(commands) = commands {
        router = router.merge(
            Router::new()
                .route(COMMANDS_PATH, post(command))
                .route(RECEIPT_ROUTE, get(receipt))
                .with_state(commands),
        );
    }
    router
        .fallback(|| async { failure(StatusCode::NOT_FOUND, "not_found") })
        .method_not_allowed_fallback(|| async {
            failure(StatusCode::METHOD_NOT_ALLOWED, "method_not_allowed")
        })
        .layer(middleware::from_fn_with_state(state.clone(), guard))
        .with_state(state)
}

/// Limits first, then the signature, before anything reads game state.
async fn guard(State(state): State<Listener>, request: Request, next: Next) -> Response {
    let Ok(_slot) = state.slots.clone().try_acquire_owned() else {
        return failure(StatusCode::SERVICE_UNAVAILABLE, "busy");
    };
    tokio::time::timeout(REQUEST_LIMIT, async move {
        let (parts, body) = request.into_parts();
        let limit = if parts.method == axum::http::Method::POST && parts.uri.path() == COMMANDS_PATH
        {
            COMMAND_BODY_LIMIT
        } else {
            BODY_LIMIT
        };
        let Ok(body) = to_bytes(body, limit).await else {
            return failure(StatusCode::PAYLOAD_TOO_LARGE, "too_large");
        };
        let target = parts
            .uri
            .path_and_query()
            .map_or_else(|| parts.uri.path(), |target| target.as_str());
        let signed = Signed {
            method: parts.method.as_str(),
            target,
            body: &body,
        };
        if state
            .keys
            .verify(signed, presented(&parts.headers), state.clock.now())
            .is_err()
        {
            return failure(StatusCode::UNAUTHORIZED, "unauthorized");
        }
        next.run(Request::from_parts(parts, Body::from(body))).await
    })
    .await
    .unwrap_or_else(|_| failure(StatusCode::SERVICE_UNAVAILABLE, "timeout"))
}

fn presented(headers: &HeaderMap) -> Presented<'_> {
    let value = |name| {
        let mut values = headers.get_all(name).iter();
        match (values.next(), values.next()) {
            (Some(value), None) => value.to_str().ok(),
            _ => None,
        }
    };
    Presented {
        key: value(KEY_HEADER),
        issued_at: value(ISSUED_AT_HEADER),
        request_id: value(REQUEST_ID_HEADER),
        signature: value(SIGNATURE_HEADER),
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Page {
    cursor: Option<String>,
}

struct Malformed;

fn cursor(query: Result<Query<Page>, QueryRejection>) -> Result<Option<Uuid>, Malformed> {
    let Query(page) = query.map_err(|_| Malformed)?;
    page.cursor
        .map(|text| {
            Uuid::parse_str(&text)
                .ok()
                .filter(|id| !id.is_nil() && id.to_string() == text)
                .ok_or(Malformed)
        })
        .transpose()
}

async fn snapshot(State(state): State<Listener>) -> Response {
    reply(state.source.snapshot())
}

async fn rooms(
    State(state): State<Listener>,
    query: Result<Query<Page>, QueryRejection>,
) -> Response {
    match cursor(query) {
        Ok(after) => reply(state.source.rooms(after)),
        Err(Malformed) => failure(StatusCode::BAD_REQUEST, "malformed"),
    }
}

async fn matches(
    State(state): State<Listener>,
    query: Result<Query<Page>, QueryRejection>,
) -> Response {
    match cursor(query) {
        Ok(after) => reply(state.source.matches(after)),
        Err(Malformed) => failure(StatusCode::BAD_REQUEST, "malformed"),
    }
}

async fn command(State(commands): State<Arc<CommandService>>, body: Bytes) -> Response {
    let Ok(request) = serde_json::from_slice::<CommandRequest>(&body) else {
        return failure(StatusCode::BAD_REQUEST, "malformed");
    };
    match commands.run(request).await {
        Ok(receipt) => ok(receipt),
        Err(refusal) => refused(refusal),
    }
}

async fn receipt(State(commands): State<Arc<CommandService>>, Path(key): Path<String>) -> Response {
    let Some(key) = Uuid::parse_str(&key)
        .ok()
        .filter(|id| !id.is_nil() && id.to_string() == key)
    else {
        return failure(StatusCode::BAD_REQUEST, "malformed");
    };
    match commands.receipt(key).await {
        Ok(Some(receipt)) => ok(receipt),
        Ok(None) => failure(StatusCode::NOT_FOUND, "not_found"),
        Err(refusal) => refused(refusal),
    }
}

fn refused(refusal: CommandRefusal) -> Response {
    match refusal {
        CommandRefusal::Disabled => failure(StatusCode::NOT_FOUND, "not_found"),
        CommandRefusal::Malformed => failure(StatusCode::BAD_REQUEST, "malformed"),
        CommandRefusal::Forbidden => failure(StatusCode::FORBIDDEN, "forbidden"),
        CommandRefusal::KeyReused => failure(StatusCode::CONFLICT, "command_key_reused"),
        CommandRefusal::Unavailable => failure(StatusCode::SERVICE_UNAVAILABLE, "unavailable"),
    }
}

fn ok<T: Serialize>(value: T) -> Response {
    ([(header::CACHE_CONTROL, "no-store")], Json(value)).into_response()
}

fn reply<T: Serialize, E>(result: Result<T, E>) -> Response {
    match result {
        Ok(value) => ok(value),
        Err(_) => failure(StatusCode::SERVICE_UNAVAILABLE, "unavailable"),
    }
}

#[derive(Serialize)]
struct Failure {
    code: &'static str,
}

fn failure(status: StatusCode, code: &'static str) -> Response {
    (
        status,
        [(header::CACHE_CONTROL, "no-store")],
        Json(Failure { code }),
    )
        .into_response()
}

#[derive(Debug)]
pub struct OpsConfig {
    /// `host:port`; in compose a name that only the ops network resolves.
    pub bind: String,
    pub keys: OpsKeys,
    /// `LIAR_OPS_COMMANDS`: sanctions stay off until the policy documents describe them.
    pub commands: CommandAccess,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OpsConfigError;

/// Both values or neither: without them the listener stays closed, as in local development.
pub fn load_ops_config(
    read: impl Fn(&str) -> Option<String>,
) -> Result<Option<OpsConfig>, OpsConfigError> {
    let commands = match read("LIAR_OPS_COMMANDS").as_deref() {
        None | Some("disabled") => CommandAccess::Disabled,
        Some("operations") => CommandAccess::Operations,
        Some("enabled") => CommandAccess::All,
        Some(_) => return Err(OpsConfigError),
    };
    match (read("LIAR_OPS_BIND"), read("LIAR_OPS_KEYS")) {
        (None, None) if commands != CommandAccess::Disabled => Err(OpsConfigError),
        (None, None) => Ok(None),
        (Some(bind), Some(keys)) => {
            let port = bind
                .rsplit_once(':')
                .and_then(|(host, port)| (!host.is_empty()).then_some(port))
                .and_then(|port| port.parse::<u16>().ok());
            if bind.len() > BIND_LIMIT || !matches!(port, Some(1..)) {
                return Err(OpsConfigError);
            }
            let keys = OpsKeys::parse(&keys).map_err(|_| OpsConfigError)?;
            Ok(Some(OpsConfig {
                bind,
                keys,
                commands,
            }))
        }
        _ => Err(OpsConfigError),
    }
}
