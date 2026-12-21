//! Drives the real router and a real, isolated PostgreSQL database through a small browser.
#![allow(dead_code)]
use axum::{
    Router,
    body::{Body, to_bytes},
    http::{HeaderMap, Request, StatusCode, header},
};
use liar_admin_protocol::{BACKGROUND_HEADER, Environment, REQUEST_HEADER};
use liar_admin_server::{
    domain::{AdminError, DigestKeys, InvitationCode, pkce_challenge},
    http::{self, AdminConfig},
    infra::{PgStore, WebauthnPasskeys},
    ports::{Clock, OidcVerifier, OperatorStore, PortFuture},
};
use serde_json::{Value, json};
use sqlx::{AssertSqlSafe, Connection, PgConnection, PgPool, postgres::PgPoolOptions};
use std::{
    collections::HashMap,
    path::Path,
    str::FromStr,
    sync::{
        Arc,
        atomic::{AtomicI64, Ordering},
    },
};
use tower::ServiceExt;
use url::Url;
use uuid::Uuid;
use webauthn_authenticator_rs::{WebauthnAuthenticator, softpasskey::SoftPasskey};
use zeroize::Zeroizing;

pub const ORIGIN: &str = "https://admin.example.test";
pub const START: i64 = 1_800_000_000;

pub struct TestClock(AtomicI64);
impl TestClock {
    pub fn advance(&self, seconds: i64) {
        self.0.fetch_add(seconds, Ordering::SeqCst);
    }
}
impl Clock for TestClock {
    fn now(&self) -> i64 {
        self.0.load(Ordering::SeqCst)
    }
}

/// The "code" carries what a provider would remember, so the proof is still checked.
struct FakeOidc;
impl OidcVerifier for FakeOidc {
    fn authorization_url(&self, state: &str, nonce: &str, challenge: &str) -> String {
        Url::parse_with_params(
            "https://provider.example.test/authorize",
            [("state", state), ("nonce", nonce), ("challenge", challenge)],
        )
        .unwrap()
        .into()
    }
    fn verify<'a>(
        &'a self,
        code: &'a str,
        verifier: &'a str,
        nonce: &'a str,
        _now: i64,
    ) -> PortFuture<'a, Zeroizing<String>> {
        Box::pin(async move {
            let parts: Vec<_> = code.split('|').collect();
            if parts[0] == "provider-offline" {
                return Err(AdminError::Unavailable);
            }
            if parts[1] != nonce || parts[2] != pkce_challenge(verifier) {
                return Err(AdminError::Forbidden);
            }
            Ok(Zeroizing::new(parts[0].into()))
        })
    }
}

pub struct Harness {
    pub app: Router,
    pub clock: Arc<TestClock>,
    pub store: Arc<PgStore>,
    /// Superuser connection for assertions; the application never uses it.
    pub root: PgPool,
    database: String,
}
impl Harness {
    pub async fn new() -> Self {
        let server = std::env::var("DATABASE_URL").expect("DATABASE_URL is required");
        let database = format!("admin_test_{}", Uuid::new_v4().simple());
        let mut connection = PgConnection::connect(&server).await.unwrap();
        for statement in [
            "DO $$BEGIN CREATE ROLE liar_admin_auth NOLOGIN; EXCEPTION WHEN duplicate_object OR unique_violation THEN NULL; END$$".to_string(),
            "DO $$BEGIN CREATE ROLE liar_app NOLOGIN; EXCEPTION WHEN duplicate_object OR unique_violation THEN NULL; END$$".to_string(),
            format!("CREATE DATABASE {database}"),
        ] {
            sqlx::raw_sql(AssertSqlSafe(statement)).execute(&mut connection).await.unwrap();
        }
        let mut url = Url::parse(&server).unwrap();
        url.set_path(&database);
        let root = PgPoolOptions::new()
            .max_connections(2)
            .connect(url.as_str())
            .await
            .unwrap();
        let repository = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        sqlx::migrate::Migrator::new(repository.join("migrations"))
            .await
            .unwrap()
            .run(&root)
            .await
            .unwrap();
        for file in ["deploy/serving-grants.sql", "deploy/admin/admin-grants.sql"] {
            let grants = std::fs::read_to_string(repository.join(file)).unwrap();
            sqlx::raw_sql(AssertSqlSafe(grants))
                .execute(&root)
                .await
                .unwrap();
        }
        // Every request in these tests runs with the restricted role that production uses.
        let pool = PgPoolOptions::new()
            .max_connections(4)
            .after_connect(|connection, _| {
                Box::pin(async move {
                    sqlx::query("SET ROLE liar_admin_auth")
                        .execute(connection)
                        .await?;
                    Ok(())
                })
            })
            .connect(url.as_str())
            .await
            .unwrap();
        let clock = Arc::new(TestClock(AtomicI64::new(START)));
        let store = Arc::new(PgStore::new(pool));
        let app = http::router(
            store.clone(),
            Arc::new(FakeOidc),
            Arc::new(WebauthnPasskeys::new(&Url::parse(ORIGIN).unwrap()).unwrap()),
            clock.clone(),
            DigestKeys::new(1, vec![(1, [7; 32])]).unwrap(),
            AdminConfig {
                origin: ORIGIN.into(),
                environment: Environment::Staging,
            },
        );
        Self {
            app,
            clock,
            store,
            root,
            database,
        }
    }
    pub fn database(&self) -> &str {
        &self.database
    }
    pub async fn close(self) {
        drop(self.app);
        self.store.close().await;
        self.root.close().await;
        let mut connection = PgConnection::connect(&std::env::var("DATABASE_URL").unwrap())
            .await
            .unwrap();
        let statement = format!("DROP DATABASE {} WITH (FORCE)", self.database);
        sqlx::raw_sql(AssertSqlSafe(statement))
            .execute(&mut connection)
            .await
            .unwrap();
    }
    pub fn browser(&self) -> Browser {
        Browser {
            app: self.app.clone(),
            cookies: HashMap::new(),
            source: Uuid::new_v4().to_string(),
            passkey: SoftPasskey::new(true),
        }
    }
    pub async fn bootstrap_code(&self) -> String {
        let code = InvitationCode::generate().unwrap();
        self.store
            .bootstrap(code.hash(), self.clock.now())
            .await
            .unwrap();
        code.expose().to_string()
    }
    /// First owner, signed in through the real enrollment steps.
    pub async fn owner(&self) -> Browser {
        let code = self.bootstrap_code().await;
        let mut browser = self.browser();
        browser.enroll(&code, "owner-subject", "첫 관리자").await;
        browser
    }
    pub async fn member(&self, owner: &mut Browser, role: &str) -> Browser {
        // Leaves the one-second query window the previous steps used.
        self.clock.advance(1);
        owner.reauthenticate().await;
        let invitation = owner
            .post("/api/operators/invitations", json!({"role": role}))
            .await
            .ok();
        let mut browser = self.browser();
        browser
            .enroll(
                invitation["code"].as_str().unwrap(),
                &format!("{role}-subject-{}", Uuid::new_v4()),
                role,
            )
            .await;
        self.clock.advance(1);
        browser
    }
    pub async fn audit(&self) -> Vec<(String, String, Option<String>, Option<Uuid>)> {
        sqlx::query_as("SELECT action,outcome,reason_code,operator_id FROM ops_admin.operator_audit_events ORDER BY id")
            .fetch_all(&self.root)
            .await
            .unwrap()
    }
    pub async fn count(&self, table: &str) -> i64 {
        sqlx::query_scalar(AssertSqlSafe(format!(
            "SELECT count(*) FROM ops_admin.{table}"
        )))
        .fetch_one(&self.root)
        .await
        .unwrap()
    }
}

#[derive(Debug)]
pub struct Reply {
    pub status: StatusCode,
    pub headers: HeaderMap,
    pub body: Value,
}
impl Reply {
    pub fn ok(self) -> Value {
        assert!(self.status.is_success(), "{} {}", self.status, self.body);
        self.body
    }
    #[track_caller]
    pub fn error(&self, status: u16, code: &str) {
        assert_eq!(
            (self.status.as_u16(), self.body["error"].as_str()),
            (status, Some(code))
        );
    }
    pub fn location(&self) -> &str {
        self.headers[header::LOCATION].to_str().unwrap()
    }
    pub fn cookie(&self, name: &str) -> Option<&str> {
        self.headers
            .get_all(header::SET_COOKIE)
            .iter()
            .filter_map(|value| value.to_str().ok())
            .find(|value| value.starts_with(&format!("{name}=")))
    }
}

pub struct Browser {
    app: Router,
    pub cookies: HashMap<String, String>,
    pub source: String,
    pub passkey: SoftPasskey,
}
impl Browser {
    pub async fn send(
        &mut self,
        method: &str,
        path: &str,
        body: Option<Value>,
        edit: impl FnOnce(&mut HeaderMap),
    ) -> Reply {
        let mut headers = HeaderMap::new();
        headers.insert(REQUEST_HEADER, "1".parse().unwrap());
        headers.insert("x-real-ip", self.source.parse().unwrap());
        if method != "GET" {
            headers.insert(header::ORIGIN, ORIGIN.parse().unwrap());
        }
        if body.is_some() {
            headers.insert(header::CONTENT_TYPE, "application/json".parse().unwrap());
        }
        if !self.cookies.is_empty() {
            let line: Vec<_> = self
                .cookies
                .iter()
                .map(|(k, v)| format!("{k}={v}"))
                .collect();
            headers.insert(header::COOKIE, line.join("; ").parse().unwrap());
        }
        edit(&mut headers);
        let mut request = Request::builder()
            .method(method)
            .uri(path)
            .body(body.map_or_else(Body::empty, |body| Body::from(body.to_string())))
            .unwrap();
        *request.headers_mut() = headers;
        let response = self.app.clone().oneshot(request).await.unwrap();
        let (parts, body) = response.into_parts();
        for value in parts.headers.get_all(header::SET_COOKIE) {
            let (pair, rest) = value.to_str().unwrap().split_once(';').unwrap();
            let (name, value) = pair.split_once('=').unwrap();
            if rest.contains("Max-Age=0") {
                self.cookies.remove(name);
            } else {
                self.cookies.insert(name.into(), value.into());
            }
        }
        let bytes = to_bytes(body, 1 << 20).await.unwrap();
        Reply {
            status: parts.status,
            headers: parts.headers,
            body: serde_json::from_slice(&bytes).unwrap_or(Value::Null),
        }
    }
    pub async fn get(&mut self, path: &str) -> Reply {
        self.send("GET", path, None, |_| {}).await
    }
    pub async fn refresh(&mut self, path: &str) -> Reply {
        self.send("GET", path, None, |headers| {
            headers.insert(BACKGROUND_HEADER, "1".parse().unwrap());
        })
        .await
    }
    pub async fn post(&mut self, path: &str, body: Value) -> Reply {
        self.send("POST", path, Some(body), |_| {}).await
    }
    pub async fn delete(&mut self, path: &str) -> Reply {
        self.send("DELETE", path, None, |_| {}).await
    }
    /// Follows the provider redirect the way a browser would and returns the callback reply.
    pub async fn provider(&mut self, started: &Value, subject: &str) -> Reply {
        let path = callback(started, subject);
        self.send("GET", &path, None, |headers| {
            headers.remove(REQUEST_HEADER);
        })
        .await
    }
    pub async fn enroll(&mut self, code: &str, subject: &str, name: &str) -> Value {
        let started = self
            .post("/api/auth/invitations/redeem", json!({"code": code}))
            .await
            .ok();
        let reply = self.provider(&started, subject).await;
        assert_eq!(reply.location(), format!("{ORIGIN}/login?result=enroll"));
        self.finish_enrollment(name).await.ok();
        self.get("/api/session").await.ok()
    }
    pub async fn finish_enrollment(&mut self, name: &str) -> Reply {
        let options = self
            .post(
                "/api/auth/passkey/register/options",
                json!({"display_name": name}),
            )
            .await
            .ok();
        let credential = self.register(&options);
        self.post(
            "/api/auth/passkey/register",
            json!({"display_name": name, "passkey_label": "시험 기기", "credential": credential}),
        )
        .await
    }
    pub async fn sign_in(&mut self, subject: &str) -> Reply {
        let started = self.post("/api/auth/login/start", json!({})).await.ok();
        let reply = self.provider(&started, subject).await;
        if reply.location() != format!("{ORIGIN}/login?result=passkey") {
            return reply;
        }
        let options = self
            .post("/api/auth/passkey/assert/options", json!({}))
            .await
            .ok();
        let credential = self.assert(&options);
        self.post(
            "/api/auth/passkey/assert",
            json!({"credential": credential}),
        )
        .await
    }
    pub async fn reauthenticate(&mut self) {
        let options = self.post("/api/auth/reauth/options", json!({})).await.ok();
        let credential = self.assert(&options);
        self.post("/api/auth/reauth", json!({"credential": credential}))
            .await
            .ok();
    }
    pub fn register(&mut self, options: &Value) -> Value {
        let options = serde_json::from_value(options["options"].clone()).unwrap();
        let origin = Url::from_str(ORIGIN).unwrap();
        serde_json::to_value(self.passkey.do_registration(origin, options).unwrap()).unwrap()
    }
    pub fn assert(&mut self, options: &Value) -> Value {
        let options = serde_json::from_value(options["options"].clone()).unwrap();
        let origin = Url::from_str(ORIGIN).unwrap();
        serde_json::to_value(self.passkey.do_authentication(origin, options).unwrap()).unwrap()
    }
}

pub fn callback(started: &Value, subject: &str) -> String {
    let url = Url::parse(started["authorization_url"].as_str().unwrap()).unwrap();
    let query: HashMap<_, _> = url.query_pairs().into_owned().collect();
    let code = format!("{subject}|{}|{}", query["nonce"], query["challenge"]);
    let mut target = Url::parse(ORIGIN)
        .unwrap()
        .join("/api/auth/google/callback")
        .unwrap();
    target
        .query_pairs_mut()
        .append_pair("code", &code)
        .append_pair("state", &query["state"]);
    format!("{}?{}", target.path(), target.query().unwrap())
}
