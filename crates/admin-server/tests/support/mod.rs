//! Drives the real router and a real, isolated PostgreSQL database through a small browser.
#![allow(dead_code)]
mod database;

use axum::{
    Router,
    body::{Body, to_bytes},
    http::{HeaderMap, Request, StatusCode, header},
};
use database::Database;
use liar_admin_protocol::{BACKGROUND_HEADER, Environment, REQUEST_HEADER};
use liar_admin_server::{
    domain::InvitationCode,
    http::{self, AdminConfig},
    infra::{PgReadModel, PgStore, WebauthnPasskeys},
    ports::{Clock, OperatorStore},
};
use serde_json::{Value, json};
use sqlx::{AssertSqlSafe, PgPool};
use std::{
    collections::HashMap,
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

pub struct Harness {
    pub app: Router,
    pub clock: Arc<TestClock>,
    pub store: Arc<PgStore>,
    reads: Arc<PgReadModel>,
    /// Superuser connection for assertions; the application never uses it.
    pub root: PgPool,
    database: String,
}
impl Harness {
    pub async fn new() -> Self {
        Self::with_live(Arc::new(liar_admin_server::ports::NoLiveFeed)).await
    }
    /// With a game server listener to ask, or a stand-in for one.
    pub async fn with_live(live: Arc<dyn liar_admin_server::ports::LiveFeed>) -> Self {
        Self::with_game(live, Arc::new(liar_admin_server::ports::NoCommands)).await
    }
    /// With a game server to send commands to, or a stand-in for one.
    pub async fn with_game(
        live: Arc<dyn liar_admin_server::ports::LiveFeed>,
        commands: Arc<dyn liar_admin_server::ports::CommandSender>,
    ) -> Self {
        let Database {
            name,
            root,
            serving,
            reads,
        } = Database::create("admin_test").await;
        let clock = Arc::new(TestClock(AtomicI64::new(START)));
        let store = Arc::new(PgStore::new(serving));
        let reads = Arc::new(PgReadModel::new(reads));
        let app = http::router(
            store.clone(),
            http::GamePorts {
                model: reads.clone(),
                live,
                commands,
            },
            Arc::new(WebauthnPasskeys::new(&Url::parse(ORIGIN).unwrap()).unwrap()),
            clock.clone(),
            AdminConfig {
                origin: ORIGIN.into(),
                environment: Environment::Staging,
            },
        );
        Self {
            app,
            clock,
            store,
            reads,
            root,
            database: name,
        }
    }
    pub fn database(&self) -> &str {
        &self.database
    }
    pub async fn close(self) {
        drop(self.app);
        self.store.close().await;
        self.reads.close().await;
        self.root.close().await;
        database::drop(&self.database).await;
    }
    pub fn browser(&self) -> Browser {
        Browser {
            app: self.app.clone(),
            cookies: HashMap::new(),
            source: Uuid::new_v4().to_string(),
            passkey: SoftPasskey::new(true),
            keys: Vec::new(),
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
        browser.enroll(&code, "첫 관리자").await;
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
            .enroll(invitation["code"].as_str().unwrap(), role)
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
    /// What a credential-storing authenticator remembers for each passkey: the credential ID
    /// and the user handle, both base64url. The software key cannot keep them itself.
    pub keys: Vec<(String, String)>,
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
    pub async fn redeem(&mut self, code: &str) -> Reply {
        self.post("/api/auth/invitations/redeem", json!({"code": code}))
            .await
    }
    pub async fn enroll(&mut self, code: &str, name: &str) -> Value {
        let reply = self.redeem(code).await;
        assert_eq!(reply.status, StatusCode::NO_CONTENT, "{}", reply.body);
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
    /// Signs in without a username, with the newest passkey this browser's device holds.
    pub async fn sign_in(&mut self) -> Reply {
        let options = self
            .post("/api/auth/passkey/assert/options", json!({}))
            .await
            .ok();
        let credential = self.discover(&options);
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
        let mut options = options["options"].clone();
        let selection = &mut options["publicKey"]["authenticatorSelection"];
        assert_eq!(
            selection["residentKey"],
            json!("required"),
            "every passkey must be kept by the authenticator to sign in without a username"
        );
        // The software key refuses to keep credentials; `keys` keeps them instead.
        selection["residentKey"] = json!("discouraged");
        selection["requireResidentKey"] = json!(false);
        let user = options["publicKey"]["user"]["id"]
            .as_str()
            .unwrap()
            .to_string();
        let options = serde_json::from_value(options).unwrap();
        let origin = Url::from_str(ORIGIN).unwrap();
        let credential =
            serde_json::to_value(self.passkey.do_registration(origin, options).unwrap()).unwrap();
        self.keys
            .push((credential["id"].as_str().unwrap().to_string(), user));
        credential
    }
    /// Answers a username-less challenge the way the browser does with the newest passkey.
    pub fn discover(&mut self, options: &Value) -> Value {
        let (id, user) = self
            .keys
            .last()
            .expect("this device holds no passkey")
            .clone();
        self.discover_with(options, &id, &user)
    }
    /// Answers with the given stored credential and whatever user handle the caller chooses.
    pub fn discover_with(&mut self, options: &Value, id: &str, user: &str) -> Value {
        let mut options = options["options"].clone();
        assert!(
            options.get("mediation").is_none_or(Value::is_null),
            "the sign-in is a button, not an autofill prompt: {options}"
        );
        let allowed = &options["publicKey"]["allowCredentials"];
        assert!(
            allowed.is_null() || allowed == &json!([]),
            "the server must not know who signs in: {allowed}"
        );
        options["publicKey"]["allowCredentials"] = json!([{"type": "public-key", "id": id}]);
        let options = serde_json::from_value(options).unwrap();
        let origin = Url::from_str(ORIGIN).unwrap();
        let mut credential =
            serde_json::to_value(self.passkey.do_authentication(origin, options).unwrap()).unwrap();
        credential["response"]["userHandle"] = json!(user);
        credential
    }
    pub fn assert(&mut self, options: &Value) -> Value {
        let options = serde_json::from_value(options["options"].clone()).unwrap();
        let origin = Url::from_str(ORIGIN).unwrap();
        serde_json::to_value(self.passkey.do_authentication(origin, options).unwrap()).unwrap()
    }
}
