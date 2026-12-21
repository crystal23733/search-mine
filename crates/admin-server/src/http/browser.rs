use crate::domain::{FLOW_LIFETIME, SESSION_ABSOLUTE, SecretToken};
use axum::{
    extract::FromRequestParts,
    http::{HeaderMap, HeaderName, HeaderValue, Method, header, request::Parts},
};
use liar_admin_protocol::{BACKGROUND_HEADER, REQUEST_HEADER};
use std::convert::Infallible;

const SESSION_COOKIE: &str = "__Host-liar_admin";
const FLOW_COOKIE: &str = "__Host-liar_admin_flow";

/// What a request says about its browser. Nothing here is proof of access by itself.
pub(super) struct Caller {
    pub session: Option<SecretToken>,
    pub flow: Option<SecretToken>,
    pub background: bool,
    /// Set by the operator nginx from the tailnet address; used only for in-memory limits.
    pub source: String,
}
impl<S: Send + Sync> FromRequestParts<S> for Caller {
    type Rejection = Infallible;
    async fn from_request_parts(parts: &mut Parts, _: &S) -> Result<Self, Infallible> {
        let headers = &parts.headers;
        Ok(Self {
            session: cookie(headers, SESSION_COOKIE),
            flow: cookie(headers, FLOW_COOKIE),
            background: headers.contains_key(BACKGROUND_HEADER),
            source: single(headers, "x-real-ip")
                .filter(|value| value.len() <= 64)
                .unwrap_or("unknown")
                .into(),
        })
    }
}

fn single<'a>(headers: &'a HeaderMap, name: &str) -> Option<&'a str> {
    let mut values = headers.get_all(name).iter();
    let value = values.next()?.to_str().ok()?;
    values.next().is_none().then_some(value)
}

/// A repeated cookie is ambiguous, so it counts as absent.
fn cookie(headers: &HeaderMap, name: &str) -> Option<SecretToken> {
    let mut found = headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|line| line.split(';'))
        .filter_map(|pair| pair.trim().split_once('='))
        .filter(|(key, _)| *key == name);
    let (_, value) = found.next()?;
    if found.next().is_some() {
        return None;
    }
    SecretToken::parse(value).ok()
}

/// Browsers omit `Origin` on same-origin reads but always send it on writes.
pub(super) fn trusted(method: &Method, headers: &HeaderMap, origin: &str) -> bool {
    let reading = matches!(*method, Method::GET | Method::HEAD);
    let origin_matches = match headers.contains_key(header::ORIGIN) {
        true => single(headers, "origin") == Some(origin),
        false => reading,
    };
    origin_matches && single(headers, REQUEST_HEADER) == Some("1")
}

type SetCookie = (HeaderName, HeaderValue);

pub(super) fn session_cookie(token: &SecretToken) -> SetCookie {
    set(SESSION_COOKIE, &token.expose(), "Strict", SESSION_ABSOLUTE)
}
/// Lax, because the provider's redirect back to us is a cross-site navigation.
pub(super) fn flow_cookie(token: &SecretToken) -> SetCookie {
    // Covers the redirect and then the passkey step, which the server limits separately.
    set(FLOW_COOKIE, &token.expose(), "Lax", 2 * FLOW_LIFETIME)
}
pub(super) fn clear_session() -> SetCookie {
    set(SESSION_COOKIE, "", "Strict", 0)
}
pub(super) fn clear_flow() -> SetCookie {
    set(FLOW_COOKIE, "", "Lax", 0)
}
fn set(name: &str, value: &str, same_site: &str, age: i64) -> SetCookie {
    let line =
        format!("{name}={value}; Path=/; HttpOnly; Secure; SameSite={same_site}; Max-Age={age}");
    let mut value = HeaderValue::from_str(&line).unwrap_or(HeaderValue::from_static(""));
    value.set_sensitive(true);
    (header::SET_COOKIE, value)
}
