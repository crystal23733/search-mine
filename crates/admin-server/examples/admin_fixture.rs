//! Loopback-only fixture for the browser tests: the real operator API, a throwaway database
//! and a stand-in for Google. Production never contains the `/__fixture` routes.
#[path = "../tests/support/database.rs"]
mod database;

use axum::{
    Form, Json, Router,
    extract::{Path, Query, State},
    http::StatusCode,
    response::{Html, IntoResponse, Redirect, Response},
    routing::{get, post},
};
use database::Database;
use jsonwebtoken::{Algorithm, EncodingKey, Header};
use liar_admin_protocol::Environment;
use liar_admin_server::{
    domain::{DigestKeys, InvitationCode, pkce_challenge},
    http::{self, AdminConfig},
    infra::{GoogleEndpoints, GoogleOidc, PgReadModel, PgStore, WebauthnPasskeys},
    ports::{Clock, OperatorStore},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    sync::{
        Arc, Mutex,
        atomic::{AtomicI64, Ordering},
    },
    time::{SystemTime, UNIX_EPOCH},
};
use url::Url;
use uuid::Uuid;
use zeroize::Zeroizing;

const ORIGIN: &str = "https://localhost:8444";
const LISTEN: &str = "127.0.0.1:3003";
const CLIENT: &str = "fixture-client";
const SECRET: &str = "fixture-secret";
const KEY: &[u8] = include_bytes!("../../server/tests/fixtures/auth/rsa-test-only.pem");
const KEYS: &str = include_str!("../../server/tests/fixtures/auth/jwks.json");

/// Real time plus the hours a test wants to skip.
#[derive(Default)]
struct FixtureClock(AtomicI64);
impl Clock for FixtureClock {
    fn now(&self) -> i64 {
        let real = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
        real.as_secs() as i64 + self.0.load(Ordering::SeqCst)
    }
}

#[derive(Clone, Serialize, Deserialize)]
struct Consent {
    redirect_uri: String,
    state: String,
    nonce: String,
    code_challenge: String,
    scope: String,
}
struct Fixture {
    clock: Arc<FixtureClock>,
    store: Arc<PgStore>,
    consents: Mutex<HashMap<String, Consent>>,
    /// Single-use codes with the account that was chosen.
    codes: Mutex<HashMap<String, (Consent, String)>>,
}
type Shared = State<Arc<Fixture>>;

async fn consent(State(fixture): Shared, Query(consent): Query<Consent>) -> Response {
    if consent.scope != "openid" {
        return (StatusCode::BAD_REQUEST, "unexpected scope").into_response();
    }
    let id = Uuid::new_v4().to_string();
    fixture.consents.lock().unwrap().insert(id.clone(), consent);
    Html(format!(
        r#"<!doctype html><html lang="en"><title>Fixture provider</title><h1>Fixture provider</h1>
<form action="/__fixture/google/approve"><input type="hidden" name="consent" value="{id}">
<label>Account <input name="subject" required></label><button>Allow</button></form>
<a href="/__fixture/google/cancel?consent={id}">Cancel</a></html>"#
    ))
    .into_response()
}

#[derive(Deserialize)]
struct Answer {
    consent: String,
    subject: Option<String>,
}
async fn answer(
    State(fixture): Shared,
    Path(action): Path<String>,
    Query(answer): Query<Answer>,
) -> Response {
    let consent = fixture.consents.lock().unwrap().remove(&answer.consent);
    let Some(consent) = consent else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let mut back = Url::parse(&consent.redirect_uri).unwrap();
    back.query_pairs_mut().append_pair("state", &consent.state);
    match (action.as_str(), answer.subject) {
        ("approve", Some(subject)) => {
            let code = Uuid::new_v4().to_string();
            back.query_pairs_mut().append_pair("code", &code);
            let mut codes = fixture.codes.lock().unwrap();
            codes.insert(code, (consent, subject));
        }
        _ => {
            back.query_pairs_mut().append_pair("error", "access_denied");
        }
    }
    Redirect::to(back.as_str()).into_response()
}

async fn token(State(fixture): Shared, Form(form): Form<HashMap<String, String>>) -> Response {
    let field = |name: &str| form.get(name).map(String::as_str).unwrap_or_default();
    let found = fixture.codes.lock().unwrap().remove(field("code"));
    let refused = StatusCode::BAD_REQUEST.into_response();
    let Some((consent, subject)) = found else {
        return refused;
    };
    if field("client_id") != CLIENT
        || field("client_secret") != SECRET
        || field("redirect_uri") != consent.redirect_uri
        || pkce_challenge(field("code_verifier")) != consent.code_challenge
    {
        return refused;
    }
    let now = fixture.clock.now();
    let claims = json!({"iss": "https://accounts.google.com", "aud": CLIENT, "sub": subject,
        "nonce": consent.nonce, "iat": now, "exp": now + 3600});
    let mut header = Header::new(Algorithm::RS256);
    header.kid = Some("fixture-1".into());
    let key = EncodingKey::from_rsa_pem(KEY).unwrap();
    let id_token = jsonwebtoken::encode(&header, &claims, &key).unwrap();
    Json(json!({"id_token": id_token, "access_token": "unused"})).into_response()
}

async fn keys() -> Json<Value> {
    Json(serde_json::from_str(KEYS).unwrap())
}
async fn advance(State(fixture): Shared, Path(seconds): Path<i64>) -> StatusCode {
    fixture.clock.0.fetch_add(seconds, Ordering::SeqCst);
    StatusCode::NO_CONTENT
}
/// What the host tool does; refused once an active owner exists.
async fn bootstrap(State(fixture): Shared) -> Result<String, StatusCode> {
    let code = InvitationCode::generate().unwrap();
    fixture
        .store
        .bootstrap(code.hash(), fixture.clock.now())
        .await
        .map(|_| code.expose().to_string())
        .map_err(|_| StatusCode::CONFLICT)
}

#[tokio::main]
async fn main() {
    let Database {
        name,
        root,
        serving,
        reads,
    } = Database::create("admin_browser").await;
    root.close().await;
    let clock = Arc::new(FixtureClock::default());
    let store = Arc::new(PgStore::new(serving));
    let reads = Arc::new(PgReadModel::new(reads));
    let provider = Url::parse(&format!("http://{LISTEN}")).unwrap();
    let oidc = GoogleOidc::new(
        CLIENT.into(),
        Zeroizing::new(SECRET.into()),
        Url::parse(&format!("{ORIGIN}/api/auth/google/callback")).unwrap(),
        GoogleEndpoints {
            authorize: Url::parse(&format!("{ORIGIN}/__fixture/google")).unwrap(),
            token: provider.join("/__fixture/token").unwrap(),
            keys: provider.join("/__fixture/keys").unwrap(),
        },
    )
    .unwrap();
    let api = http::router(
        store.clone(),
        http::ReadPorts {
            model: reads.clone(),
            live: Arc::new(liar_admin_server::ports::NoLiveFeed),
        },
        Arc::new(oidc),
        Arc::new(WebauthnPasskeys::new(&Url::parse(ORIGIN).unwrap()).unwrap()),
        clock.clone(),
        DigestKeys::new(1, vec![(1, [7; 32])]).unwrap(),
        AdminConfig {
            origin: ORIGIN.into(),
            environment: Environment::Staging,
        },
    );
    let fixture = Router::new()
        .route("/__fixture/ready", get(async || "test-only"))
        .route("/__fixture/google", get(consent))
        .route("/__fixture/google/{action}", get(answer))
        .route("/__fixture/token", post(token))
        .route("/__fixture/keys", get(keys))
        .route("/__fixture/clock/{seconds}", post(advance))
        .route("/__fixture/bootstrap", post(bootstrap))
        .with_state(Arc::new(Fixture {
            clock,
            store: store.clone(),
            consents: Mutex::default(),
            codes: Mutex::default(),
        }));
    let listener = tokio::net::TcpListener::bind(LISTEN).await.unwrap();
    #[cfg(unix)]
    let mut terminate =
        tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()).unwrap();
    let terminated = async move {
        #[cfg(unix)]
        terminate.recv().await;
        #[cfg(not(unix))]
        std::future::pending::<()>().await;
    };
    axum::serve(listener, api.merge(fixture))
        .with_graceful_shutdown(async move {
            tokio::select! {
                _ = tokio::signal::ctrl_c() => {},
                () = terminated => {},
            }
        })
        .await
        .unwrap();
    store.close().await;
    reads.close().await;
    database::drop(&name).await;
}
