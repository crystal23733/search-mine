//! HTTP boundary: request origin, cookies, status codes. Decisions live in `application`.
mod access;
mod administration;
mod browser;
mod commands;
mod lookup;

use crate::{
    application::{
        AccessService, AdministrationService, CommandService, Gate, LiveService, LookupService,
        RequestKind,
    },
    domain::{AdminError, DigestKeys},
    ports::{
        At, Clock, CommandSender, CurrentSession, LiveFeed, OidcVerifier, PasskeyVerifier,
        ReadModel, Store,
    },
};
use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, FromRequest, Request, State},
    http::{HeaderValue, StatusCode, header},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{delete, get, post},
};
use browser::{Caller, trusted};
use liar_admin_protocol::{AdminErrorView, EntryView, Environment};
use liar_ops_protocol::Permission;
use serde::de::DeserializeOwned;
use std::sync::Arc;

/// WebAuthn responses are a few kilobytes; nothing here needs more.
const MAX_BODY: usize = 64 * 1024;

pub struct AdminConfig {
    /// Exact browser origin, without a trailing slash.
    pub origin: String,
    pub environment: Environment,
}

struct App {
    gate: Gate,
    access: AccessService,
    administration: AdministrationService,
    lookup: LookupService,
    live: LiveService,
    commands: CommandService,
    store: Arc<dyn Store>,
    config: AdminConfig,
}
type Shared = State<Arc<App>>;

impl App {
    async fn admit(
        &self,
        caller: &Caller,
        permission: Permission,
        kind: RequestKind,
    ) -> Result<(CurrentSession, At), Failure> {
        let at = self.gate.at();
        let session = self
            .gate
            .admit(
                caller.session.as_ref(),
                permission,
                kind,
                caller.background,
                at,
            )
            .await?;
        Ok((session, at))
    }
}

/// The game as the console reaches it: the database views, the live state and commands.
pub struct GamePorts {
    pub model: Arc<dyn ReadModel>,
    pub live: Arc<dyn LiveFeed>,
    pub commands: Arc<dyn CommandSender>,
}

pub fn router(
    store: Arc<dyn Store>,
    game: GamePorts,
    oidc: Arc<dyn OidcVerifier>,
    passkeys: Arc<dyn PasskeyVerifier>,
    clock: Arc<dyn Clock>,
    digests: DigestKeys,
    config: AdminConfig,
) -> Router {
    let app = Arc::new(App {
        gate: Gate::new(store.clone(), clock),
        access: AccessService::new(store.clone(), oidc, passkeys, digests),
        administration: AdministrationService::new(store.clone()),
        lookup: LookupService::new(game.model.clone(), store.clone()),
        commands: CommandService::new(store.clone(), game.model.clone(), game.commands),
        live: LiveService::new(game.live, game.model),
        store,
        config,
    });
    let api = Router::new()
        .route("/entry", get(entry))
        .route("/auth/login/start", post(access::start))
        .route("/auth/invitations/redeem", post(access::redeem))
        .route(
            "/auth/passkey/assert/options",
            post(access::assertion_options),
        )
        .route("/auth/passkey/assert", post(access::sign_in))
        .route(
            "/auth/passkey/register/options",
            post(access::enrollment_options),
        )
        .route("/auth/passkey/register", post(access::enroll))
        .route("/auth/reauth/options", post(access::reauth_options))
        .route("/auth/reauth", post(access::reauthenticate))
        .route("/auth/logout", post(access::sign_out))
        .route("/session", get(access::session))
        .route(
            "/me/passkeys",
            get(access::passkeys).post(access::add_passkey),
        )
        .route("/me/passkeys/options", post(access::passkey_options))
        .route("/me/passkeys/{id}", delete(access::remove_passkey))
        .route("/me/sessions", get(access::sessions))
        .route("/me/sessions/{id}", delete(access::revoke_session))
        .route("/operators", get(administration::operators))
        .route("/operators/invitations", post(administration::invite))
        .route("/operators/{id}/role", post(administration::change_role))
        .route("/operators/{id}/disable", post(administration::disable))
        .route("/audit", get(administration::audit))
        .route("/dashboard", get(lookup::dashboard))
        .route("/jobs", get(lookup::jobs))
        .route("/service", get(lookup::service))
        .route("/search", get(lookup::search))
        .route("/reports", get(lookup::reports))
        .route("/accounts/{id}", get(lookup::account))
        .route("/matches/{id}", get(lookup::match_detail))
        .route("/dailies", get(lookup::dailies))
        .route("/dailies/{id}/records", get(lookup::daily_records))
        .route("/live/rooms", get(lookup::live_rooms))
        .route("/live/matches", get(lookup::live_matches))
        .route("/commands", post(commands::submit))
        .fallback(async || Failure(AdminError::NotFound))
        .layer(middleware::from_fn_with_state(app.clone(), require_origin));
    Router::new()
        // The provider's redirect arrives cross-site, so it is proven by the flow cookie and
        // the single-use state instead of the operator header.
        .route("/api/auth/google/callback", get(access::callback))
        .nest("/api", api)
        .route("/health/live", get(async || StatusCode::NO_CONTENT))
        .route("/health/ready", get(ready))
        .layer(DefaultBodyLimit::max(MAX_BODY))
        .layer(middleware::map_response(async |mut response: Response| {
            let headers = response.headers_mut();
            headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
            headers.insert(
                header::REFERRER_POLICY,
                HeaderValue::from_static("no-referrer"),
            );
            headers.insert(
                header::X_CONTENT_TYPE_OPTIONS,
                HeaderValue::from_static("nosniff"),
            );
            response
        }))
        .with_state(app)
}

async fn require_origin(State(app): Shared, request: Request, next: Next) -> Response {
    if trusted(request.method(), request.headers(), &app.config.origin) {
        return next.run(request).await;
    }
    match app.gate.refuse_origin(app.gate.at()).await {
        Ok(()) => Failure(AdminError::Forbidden).into_response(),
        Err(error) => Failure(error).into_response(),
    }
}

async fn entry(State(app): Shared) -> Json<EntryView> {
    Json(EntryView {
        environment: app.config.environment,
    })
}

async fn ready(State(app): Shared) -> StatusCode {
    match app.store.ready().await {
        Ok(()) => StatusCode::NO_CONTENT,
        Err(_) => StatusCode::SERVICE_UNAVAILABLE,
    }
}

struct Failure(AdminError);
impl From<AdminError> for Failure {
    fn from(error: AdminError) -> Self {
        Self(error)
    }
}
impl IntoResponse for Failure {
    fn into_response(self) -> Response {
        let status = match self.0 {
            AdminError::Invalid
            | AdminError::InvitationInvalid
            | AdminError::ConfirmationMismatch => StatusCode::BAD_REQUEST,
            AdminError::Unauthenticated => StatusCode::UNAUTHORIZED,
            AdminError::Forbidden | AdminError::PasskeyRejected => StatusCode::FORBIDDEN,
            AdminError::NotFound => StatusCode::NOT_FOUND,
            AdminError::Conflict | AdminError::LastOwner | AdminError::LimitReached => {
                StatusCode::CONFLICT
            }
            AdminError::ReauthRequired => StatusCode::PRECONDITION_REQUIRED,
            AdminError::RateLimited => StatusCode::TOO_MANY_REQUESTS,
            AdminError::Quarantined => StatusCode::LOCKED,
            AdminError::LiveUnavailable | AdminError::Unavailable => {
                StatusCode::SERVICE_UNAVAILABLE
            }
        };
        (status, Json(AdminErrorView { error: self.0 })).into_response()
    }
}

/// JSON body whose rejection uses the same error shape as every other failure.
struct Input<T>(T);
impl<S: Send + Sync, T: DeserializeOwned> FromRequest<S> for Input<T> {
    type Rejection = Failure;
    async fn from_request(request: Request, state: &S) -> Result<Self, Failure> {
        Json::<T>::from_request(request, state)
            .await
            .map(|Json(value)| Self(value))
            .map_err(|_| Failure(AdminError::Invalid))
    }
}
