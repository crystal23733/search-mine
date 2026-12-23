//! `POST /api/v2/reports`. It exists only where reports are taken in (see the server's
//! assembly); everywhere else the path is absent.
use super::{
    Refusal, ReportAuthentication, ReportService,
    rate::{ReportRate, Slowed},
};
use crate::{
    auth::{AuthError, BrowserCookies, BrowserSecurity},
    online::SessionReader,
    results::valid_session,
};
use axum::{
    Json, Router,
    body::Bytes,
    extract::{DefaultBodyLimit, State, rejection::BytesRejection},
    http::{HeaderMap, StatusCode, Uri, header},
    middleware,
    response::{IntoResponse, Response},
    routing::post,
};
use liar_protocol::{
    online::OnlineError,
    reports::{
        MAX_REPORT_BYTES, REPORT_PROTOCOL_VERSION, ReportAccepted, ReportError, ReportRestricted,
        decode_report,
    },
};
use std::{
    sync::{Arc, Mutex},
    time::Duration,
};
use tokio::sync::Semaphore;

struct Context {
    service: Arc<ReportService>,
    sessions: Arc<dyn SessionReader>,
    security: Arc<BrowserSecurity>,
    authentication: ReportAuthentication,
    requests: Arc<Semaphore>,
    rate: Mutex<ReportRate>,
}

pub fn report_router(
    service: Arc<ReportService>,
    sessions: Arc<dyn SessionReader>,
    security: Arc<BrowserSecurity>,
    authentication: ReportAuthentication,
    requests: usize,
) -> Result<Router, OnlineError> {
    if !(1..=256).contains(&requests) {
        return Err(OnlineError::Capacity);
    }
    let context = Arc::new(Context {
        service,
        sessions,
        security,
        authentication,
        requests: Arc::new(Semaphore::new(requests)),
        rate: Mutex::new(ReportRate::new(4096)),
    });
    Ok(Router::new()
        .route("/api/v2/reports", post(handle))
        .layer(DefaultBodyLimit::max(MAX_REPORT_BYTES))
        .layer(middleware::map_response(no_store))
        .with_state(context))
}

async fn no_store(mut response: Response) -> Response {
    for (key, value) in [
        (header::CACHE_CONTROL, "no-store"),
        (header::REFERRER_POLICY, "no-referrer"),
        (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
    ] {
        response
            .headers_mut()
            .insert(key, value.parse().expect("Constant header"));
    }
    response
}

enum Answer {
    Accepted,
    Refused(ReportError),
    Restricted(ReportRestricted),
}

fn status(error: ReportError) -> StatusCode {
    match error {
        ReportError::Malformed | ReportError::UnsupportedVersion => StatusCode::BAD_REQUEST,
        ReportError::Unauthorized => StatusCode::UNAUTHORIZED,
        ReportError::Forbidden | ReportError::AccountRestricted => StatusCode::FORBIDDEN,
        ReportError::NotFound => StatusCode::NOT_FOUND,
        ReportError::ReportLimit | ReportError::RateLimited => StatusCode::TOO_MANY_REQUESTS,
        ReportError::FeatureDisabled | ReportError::Unavailable => StatusCode::SERVICE_UNAVAILABLE,
    }
}

fn slowed(cause: Slowed) -> ReportError {
    match cause {
        Slowed::Limited => ReportError::RateLimited,
        Slowed::Unavailable => ReportError::Unavailable,
    }
}

fn refused(refusal: Refusal) -> Answer {
    match refusal {
        Refusal::FeatureDisabled => Answer::Refused(ReportError::FeatureDisabled),
        Refusal::Restricted(restriction) => Answer::Restricted(ReportRestricted {
            error: ReportError::AccountRestricted,
            restriction,
        }),
        Refusal::NotFound => Answer::Refused(ReportError::NotFound),
        Refusal::LimitReached => Answer::Refused(ReportError::ReportLimit),
        Refusal::Unavailable => Answer::Refused(ReportError::Unavailable),
    }
}

async fn handle(
    State(ctx): State<Arc<Context>>,
    uri: Uri,
    headers: HeaderMap,
    body: Result<Bytes, BytesRejection>,
) -> Response {
    let answer = tokio::time::timeout(Duration::from_secs(2), file(&ctx, uri, headers, body))
        .await
        .unwrap_or(Answer::Refused(ReportError::Unavailable));
    match answer {
        Answer::Accepted => (
            StatusCode::ACCEPTED,
            Json(ReportAccepted {
                v: REPORT_PROTOCOL_VERSION,
            }),
        )
            .into_response(),
        Answer::Refused(error) => {
            (status(error), Json(serde_json::json!({ "error": error }))).into_response()
        }
        Answer::Restricted(body) => (StatusCode::FORBIDDEN, Json(body)).into_response(),
    }
}

async fn file(
    ctx: &Context,
    uri: Uri,
    headers: HeaderMap,
    body: Result<Bytes, BytesRejection>,
) -> Answer {
    match checked(ctx, uri, headers, body).await {
        Ok(answer) => answer,
        Err(error) => Answer::Refused(error),
    }
}

async fn checked(
    ctx: &Context,
    uri: Uri,
    headers: HeaderMap,
    body: Result<Bytes, BytesRejection>,
) -> Result<Answer, ReportError> {
    let clock = &ctx.authentication.clock;
    let started = clock.now();
    let cookies = BrowserCookies::parse(&headers).map_err(|_| ReportError::Malformed)?;
    ctx.security
        .require(&headers, &cookies, started)
        .map_err(|cause| {
            if cause == AuthError::Unavailable {
                ReportError::Unavailable
            } else {
                ReportError::Forbidden
            }
        })?;
    let token = cookies.session.as_ref().ok_or(ReportError::Unauthorized)?;
    if uri.query().is_some()
        || headers.get_all(header::CONTENT_TYPE).iter().count() != 1
        || headers
            .get(header::CONTENT_TYPE)
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.split(';').next())
            .map(str::trim)
            != Some("application/json")
    {
        return Err(ReportError::Malformed);
    }
    let body = body.map_err(|_| ReportError::Malformed)?;
    let request = decode_report(&body)?;
    let _permit = ctx
        .requests
        .clone()
        .try_acquire_owned()
        .map_err(|_| ReportError::Unavailable)?;
    ctx.rate
        .lock()
        .map_err(|_| ReportError::Unavailable)?
        .session(token.hash(), started)
        .map_err(slowed)?;
    let authorities = &ctx.authentication.authorities;
    let generation = authorities.generation().map_err(authority)?;
    let session = ctx
        .sessions
        .read(token.hash())
        .await
        .map_err(|_| ReportError::Unavailable)?
        .filter(|session| valid_session(session, clock.now()))
        .ok_or(ReportError::Unauthorized)?;
    // Signing out or deleting the account revokes the binding; a report racing it is refused.
    let binding = authorities
        .bind_shared(
            generation,
            session.account.id,
            token.hash(),
            session.expires_at,
            clock.now(),
        )
        .map_err(authority)?;
    ctx.rate
        .lock()
        .map_err(|_| ReportError::Unavailable)?
        .account(session.account.id, clock.now())
        .map_err(slowed)?;
    let mut revoked = binding.revoked();
    tokio::select! {
        biased;
        _ = revoked.changed() => Err(ReportError::Unauthorized),
        filed = ctx.service.file(session.account.id, request) => Ok(match filed {
            Ok(()) => Answer::Accepted,
            Err(refusal) => refused(refusal),
        }),
    }
}

fn authority(cause: OnlineError) -> ReportError {
    if cause == OnlineError::Unauthorized {
        ReportError::Unauthorized
    } else {
        ReportError::Unavailable
    }
}
