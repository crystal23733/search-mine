//! The Google adapter against a local provider with a test-only RSA key.
use axum::{
    Form, Json, Router,
    extract::State,
    http::StatusCode,
    routing::{get, post},
};
use jsonwebtoken::{Algorithm, EncodingKey, Header};
use liar_admin_server::{
    domain::AdminError,
    infra::{GoogleEndpoints, GoogleOidc},
    ports::OidcVerifier,
};
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};
use url::Url;
use zeroize::Zeroizing;

const NOW: i64 = 1_800_000_000;
const KEY: &[u8] = include_bytes!("../../server/tests/fixtures/auth/rsa-test-only.pem");
const KEYS: &str = include_str!("../../server/tests/fixtures/auth/jwks.json");

#[derive(Default)]
struct Provider {
    token: Mutex<(u16, String)>,
    keys: Mutex<Value>,
    form: Mutex<HashMap<String, String>>,
    key_requests: Mutex<usize>,
}
type Shared = State<Arc<Provider>>;

async fn token(
    State(p): Shared,
    Form(form): Form<HashMap<String, String>>,
) -> (StatusCode, String) {
    *p.form.lock().unwrap() = form;
    let (status, body) = p.token.lock().unwrap().clone();
    (StatusCode::from_u16(status).unwrap(), body)
}
async fn keys(State(p): Shared) -> Json<Value> {
    *p.key_requests.lock().unwrap() += 1;
    Json(p.keys.lock().unwrap().clone())
}

async fn start() -> (Arc<Provider>, GoogleOidc) {
    let provider = Arc::new(Provider::default());
    *provider.keys.lock().unwrap() = serde_json::from_str(KEYS).unwrap();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = Url::parse(&format!("http://{}", listener.local_addr().unwrap())).unwrap();
    let app = Router::new()
        .route("/token", post(token))
        .route("/keys", get(keys))
        .with_state(provider.clone());
    tokio::spawn(async move { axum::serve(listener, app).await });
    let oidc = GoogleOidc::new(
        "client-1".into(),
        Zeroizing::new("client-secret".into()),
        Url::parse("https://admin.example.test/api/auth/google/callback").unwrap(),
        GoogleEndpoints {
            authorize: base.join("/authorize").unwrap(),
            token: base.join("/token").unwrap(),
            keys: base.join("/keys").unwrap(),
        },
    )
    .unwrap();
    (provider, oidc)
}
fn claims() -> Value {
    json!({"iss": "https://accounts.google.com", "aud": "client-1", "sub": "1234567890",
        "nonce": "nonce-1", "iat": NOW - 5, "exp": NOW + 3600})
}
fn sign(claims: &Value, kid: Option<&str>) -> String {
    let mut header = Header::new(Algorithm::RS256);
    header.kid = kid.map(Into::into);
    jsonwebtoken::encode(&header, claims, &EncodingKey::from_rsa_pem(KEY).unwrap()).unwrap()
}
impl Provider {
    fn issue(&self, token: &str) {
        *self.token.lock().unwrap() = (
            200,
            json!({"id_token": token, "access_token": "unused"}).to_string(),
        );
    }
}

#[test]
fn authorization_asks_for_nothing_but_openid() {
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let (_, oidc) = runtime.block_on(start());
    let url = Url::parse(&oidc.authorization_url("state-1", "nonce-1", "challenge-1")).unwrap();
    let query: HashMap<_, _> = url.query_pairs().into_owned().collect();
    assert_eq!(query["scope"], "openid");
    assert_eq!(query["code_challenge_method"], "S256");
    assert_eq!(
        (query["state"].as_str(), query["nonce"].as_str()),
        ("state-1", "nonce-1")
    );
    assert_eq!(
        query["redirect_uri"],
        "https://admin.example.test/api/auth/google/callback"
    );
    assert!(!url.as_str().contains("client-secret"));
}

#[tokio::test]
async fn a_valid_code_yields_the_subject_and_proves_possession() {
    let (provider, oidc) = start().await;
    provider.issue(&sign(&claims(), Some("fixture-1")));
    let subject = oidc
        .verify("code-1", "verifier-1", "nonce-1", NOW)
        .await
        .unwrap();
    assert_eq!(subject.as_str(), "1234567890");
    let form = provider.form.lock().unwrap().clone();
    assert_eq!(
        (form["code"].as_str(), form["code_verifier"].as_str()),
        ("code-1", "verifier-1")
    );
    assert_eq!(form["client_secret"], "client-secret");
    oidc.verify("code-1", "verifier-1", "nonce-1", NOW + 60)
        .await
        .unwrap();
    assert_eq!(*provider.key_requests.lock().unwrap(), 1, "keys are cached");
}

#[tokio::test]
async fn every_wrong_claim_is_a_refusal() {
    let (provider, oidc) = start().await;
    for (name, value) in [
        ("iss", json!("https://attacker.example.test")),
        ("aud", json!("another-client")),
        ("nonce", json!("other")),
        ("exp", json!(NOW - 60)),
        ("iat", json!(NOW + 61)),
        ("azp", json!("another-client")),
        ("sub", Value::Null),
        ("exp", Value::Null),
    ] {
        let mut claims = claims();
        claims[name] = value;
        provider.issue(&sign(&claims, Some("fixture-1")));
        let result = oidc.verify("code", "verifier", "nonce-1", NOW).await;
        assert_eq!(result.err(), Some(AdminError::Forbidden), "{name}");
    }
    provider.issue(&sign(&claims(), None));
    assert!(
        oidc.verify("code", "verifier", "nonce-1", NOW)
            .await
            .is_err()
    );
    let symmetric = jsonwebtoken::encode(
        &{
            let mut header = Header::new(Algorithm::HS256);
            header.kid = Some("fixture-1".into());
            header
        },
        &claims(),
        &EncodingKey::from_secret(KEYS.as_bytes()).unwrap(),
    )
    .unwrap();
    provider.issue(&symmetric);
    assert_eq!(
        oidc.verify("code", "verifier", "nonce-1", NOW).await.err(),
        Some(AdminError::Forbidden)
    );
    let valid = sign(&claims(), Some("fixture-1"));
    let (head, signature) = valid.rsplit_once('.').unwrap();
    let swapped: String = signature.chars().rev().collect();
    provider.issue(&format!("{head}.{swapped}"));
    assert_eq!(
        oidc.verify("code", "verifier", "nonce-1", NOW).await.err(),
        Some(AdminError::Forbidden)
    );
}

#[tokio::test]
async fn outages_are_distinguished_from_refusals() {
    let (provider, oidc) = start().await;
    *provider.token.lock().unwrap() = (400, r#"{"error":"invalid_grant"}"#.into());
    assert_eq!(
        oidc.verify("code", "verifier", "nonce-1", NOW).await.err(),
        Some(AdminError::Forbidden)
    );
    for (status, body) in [
        (500, String::new()),
        (302, String::new()),
        (200, "{}".into()),
        (200, "x".repeat(200 * 1024)),
    ] {
        *provider.token.lock().unwrap() = (status, body);
        assert_eq!(
            oidc.verify("code", "verifier", "nonce-1", NOW).await.err(),
            Some(AdminError::Unavailable),
            "{status}"
        );
    }
}

#[tokio::test]
async fn unknown_keys_refresh_the_cache_at_most_once_a_minute() {
    let (provider, oidc) = start().await;
    provider.issue(&sign(&claims(), Some("fixture-1")));
    oidc.verify("code", "verifier", "nonce-1", NOW)
        .await
        .unwrap();
    provider.issue(&sign(&claims(), Some("rotated")));
    for _ in 0..5 {
        assert_eq!(
            oidc.verify("code", "verifier", "nonce-1", NOW + 30)
                .await
                .err(),
            Some(AdminError::Forbidden)
        );
    }
    assert_eq!(*provider.key_requests.lock().unwrap(), 1);
    provider.keys.lock().unwrap()["keys"][0]["kid"] = json!("rotated");
    oidc.verify("code", "verifier", "nonce-1", NOW + 60)
        .await
        .unwrap();
    assert_eq!(*provider.key_requests.lock().unwrap(), 2);
}
