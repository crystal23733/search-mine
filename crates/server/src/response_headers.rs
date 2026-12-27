//! The headers every answer of the game's JSON API carries: the cache rule, no page address
//! sent onward, and no guessing of the content type.
use axum::{
    http::{HeaderMap, HeaderValue, header},
    response::Response,
};

/// For `middleware::map_response` on routers whose answers belong to one browser.
pub(crate) async fn no_store(mut response: Response) -> Response {
    api_headers(response.headers_mut(), "no-store");
    response
}

/// The same headers with the given cache rule, for an answer anyone may cache for a moment.
pub(crate) fn api_headers(headers: &mut HeaderMap, cache: &'static str) {
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static(cache));
    headers.insert(
        header::REFERRER_POLICY,
        HeaderValue::from_static("no-referrer"),
    );
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
}
