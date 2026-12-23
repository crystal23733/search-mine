use super::ServiceControl;
use axum::{
    Json, Router,
    extract::State,
    http::{HeaderValue, StatusCode, Uri, header},
    response::{IntoResponse, Response},
    routing::get,
};
use liar_ops_protocol::service::NOTICE_LOCALES;
use liar_protocol::notices::SERVICE_STATUS_PATH;
use serde_json::json;

/// Public and the same for everyone, so it may be cached for a moment; refusals are not.
pub fn service_status_router(control: ServiceControl) -> Router {
    Router::new()
        .route(SERVICE_STATUS_PATH, get(status))
        .with_state(control)
}

/// Without a database there is no state to tell; pages then request no ads.
pub fn disabled_service_status_router() -> Router {
    Router::new().route(
        SERVICE_STATUS_PATH,
        get(|| async { refusal(StatusCode::SERVICE_UNAVAILABLE, "unavailable") }),
    )
}

async fn status(State(control): State<ServiceControl>, uri: Uri) -> Response {
    let Some(locale) = locale(uri.query()) else {
        return refusal(StatusCode::BAD_REQUEST, "malformed");
    };
    let mut response = Json(control.status(locale)).into_response();
    headers(&mut response, "public, max-age=15");
    response
}

/// No query means English; otherwise exactly one `locale` among the eight languages.
fn locale(query: Option<&str>) -> Option<&'static str> {
    let Some(query) = query else {
        return Some("en");
    };
    let value = query.strip_prefix("locale=")?;
    NOTICE_LOCALES
        .iter()
        .copied()
        .find(|locale| *locale == value)
}

fn refusal(status: StatusCode, code: &'static str) -> Response {
    let mut response = (status, Json(json!({ "error": code }))).into_response();
    headers(&mut response, "no-store");
    response
}

fn headers(response: &mut Response, cache: &'static str) {
    let headers = response.headers_mut();
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static(cache));
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    headers.insert(
        header::REFERRER_POLICY,
        HeaderValue::from_static("no-referrer"),
    );
}
