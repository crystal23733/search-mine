use axum::{
    Router,
    body::{Body, to_bytes},
    http::{Request, StatusCode, header},
};
use liar_protocol::{
    online::OnlineError,
    sanctions::{AccountRestriction, RestrictionKind, RestrictionReason},
};
use liar_server::{
    auth::*,
    online::{AuthorityRegistry, PortFuture, SessionReader},
    reports::*,
    sanctions::{GateFuture, SanctionGate},
};
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicI64, Ordering},
    },
};
use tower::ServiceExt;
use uuid::Uuid;

const MATCH: &str = "3f2b5f8e-8a51-4c43-9a0e-5d2a6c1b7e90";

struct Clock(AtomicI64);
impl AuthClock for Clock {
    fn now(&self) -> i64 {
        self.0.load(Ordering::SeqCst)
    }
}
#[derive(Default)]
struct Sessions(Mutex<HashMap<[u8; 32], Session>>);
impl SessionReader for Sessions {
    fn read(&self, hash: [u8; 32]) -> PortFuture<'_, Result<Option<Session>, OnlineError>> {
        let value = self.0.lock().unwrap().get(&hash).cloned();
        Box::pin(async move { Ok(value) })
    }
}
#[derive(Default)]
struct Store {
    filed: Mutex<Vec<Submission>>,
    answer: Mutex<Option<Result<Filed, StoreUnavailable>>>,
}
impl ReportStore for Store {
    fn file(&self, submission: Submission) -> StoreFuture<'_> {
        self.filed.lock().unwrap().push(submission);
        let answer = self.answer.lock().unwrap().unwrap_or(Ok(Filed::Accepted));
        Box::pin(async move { answer })
    }
}
struct Nobody;
impl RoomRoster for Nobody {
    fn subject(&self, _: Uuid, _: Uuid, _: u8) -> Result<Option<RoomSubject>, RosterUnavailable> {
        Ok(None)
    }
}
#[derive(Default)]
struct Gate(Mutex<Option<AccountRestriction>>);
impl SanctionGate for Gate {
    fn play_restriction(&self, _: Uuid) -> GateFuture<'_> {
        let value = *self.0.lock().unwrap();
        Box::pin(async move { Ok(value) })
    }
}
struct Switch(AtomicBool);
impl ReportSwitch for Switch {
    fn accepting(&self) -> bool {
        self.0.load(Ordering::SeqCst)
    }
}
struct User {
    account: Uuid,
    browser: SecretToken,
    token: SecretToken,
}
struct Fixture {
    app: Router,
    clock: Arc<Clock>,
    sessions: Arc<Sessions>,
    store: Arc<Store>,
    gate: Arc<Gate>,
    switch: Arc<Switch>,
    security: Arc<BrowserSecurity>,
}
impl Fixture {
    fn new() -> Self {
        let clock = Arc::new(Clock(AtomicI64::new(18000)));
        let sessions = Arc::new(Sessions::default());
        let store = Arc::new(Store::default());
        let gate = Arc::new(Gate::default());
        let switch = Arc::new(Switch(AtomicBool::new(true)));
        let security = Arc::new(BrowserSecurity::new("https://game.example", [5; 32]).unwrap());
        let service = Arc::new(ReportService::new(
            store.clone(),
            Arc::new(Nobody),
            gate.clone(),
            switch.clone(),
        ));
        let app = report_router(
            service,
            sessions.clone(),
            security.clone(),
            ReportAuthentication {
                clock: clock.clone(),
                authorities: AuthorityRegistry::new(8).unwrap(),
            },
            4,
        )
        .unwrap();
        Self {
            app,
            clock,
            sessions,
            store,
            gate,
            switch,
            security,
        }
    }
    fn user(&self) -> User {
        let user = User {
            account: Uuid::new_v4(),
            browser: SecretToken::generate().unwrap(),
            token: SecretToken::generate().unwrap(),
        };
        self.sessions.0.lock().unwrap().insert(
            user.token.hash(),
            Session {
                id: Uuid::new_v4(),
                account: Account {
                    id: user.account,
                    nickname: Some(Nickname::parse("Reporter").unwrap()),
                },
                created_at: 17000,
                authenticated_at: 17000,
                expires_at: 20000,
            },
        );
        user
    }
    fn request(&self, user: &User, body: Value) -> Request<Body> {
        Request::post("/api/v2/reports")
            .header(header::ORIGIN, "https://game.example")
            .header(header::CONTENT_TYPE, "application/json")
            .header(
                header::COOKIE,
                format!(
                    "{BROWSER_COOKIE}={}; {SESSION_COOKIE}={}",
                    user.browser.expose().as_str(),
                    user.token.expose().as_str()
                ),
            )
            .header(
                "x-liar-csrf",
                self.security
                    .csrf(&user.browser, Some(&user.token), self.clock.now())
                    .unwrap(),
            )
            .body(Body::from(body.to_string()))
            .unwrap()
    }
    async fn send(&self, request: Request<Body>) -> (StatusCode, Value, Option<String>) {
        let reply = self.app.clone().oneshot(request).await.unwrap();
        let status = reply.status();
        assert_eq!(reply.headers()[header::REFERRER_POLICY], "no-referrer");
        assert_eq!(reply.headers()[header::X_CONTENT_TYPE_OPTIONS], "nosniff");
        let cache = reply
            .headers()
            .get(header::CACHE_CONTROL)
            .map(|value| value.to_str().unwrap().to_owned());
        let body = to_bytes(reply.into_body(), 4096).await.unwrap();
        (status, serde_json::from_slice(&body).unwrap(), cache)
    }
}
fn report() -> Value {
    json!({"v":1,"context":{"kind":"match","match_id":MATCH,"seat":1},"reason":"cheating_suspected"})
}

#[tokio::test]
async fn a_received_report_answers_202_with_nothing_about_the_target() {
    let f = Fixture::new();
    let user = f.user();
    let (status, body, cache) = f.send(f.request(&user, report())).await;
    assert_eq!((status, body), (StatusCode::ACCEPTED, json!({"v":1})));
    assert_eq!(cache.as_deref(), Some("no-store"));
    assert_eq!(
        *f.store.filed.lock().unwrap(),
        [Submission::Match {
            reporter: user.account,
            match_id: Uuid::parse_str(MATCH).unwrap(),
            seat: 1,
            reason: RestrictionReason::CheatingSuspected,
        }]
    );
}

#[tokio::test]
async fn each_refusal_has_its_own_status_and_code() {
    let f = Fixture::new();
    let user = f.user();
    for (answer, status, code) in [
        (Ok(Filed::NotFound), StatusCode::NOT_FOUND, "not_found"),
        (
            Ok(Filed::LimitReached),
            StatusCode::TOO_MANY_REQUESTS,
            "report_limit",
        ),
        (
            Err(StoreUnavailable),
            StatusCode::SERVICE_UNAVAILABLE,
            "unavailable",
        ),
    ] {
        *f.store.answer.lock().unwrap() = Some(answer);
        let (got, body, _) = f.send(f.request(&user, report())).await;
        assert_eq!((got, body), (status, json!({"error":code})));
        f.clock.0.fetch_add(1, Ordering::SeqCst);
    }
    *f.store.answer.lock().unwrap() = None;
    f.switch.0.store(false, Ordering::SeqCst);
    let (status, body, _) = f.send(f.request(&user, report())).await;
    assert_eq!(
        (status, body),
        (
            StatusCode::SERVICE_UNAVAILABLE,
            json!({"error":"feature_disabled"})
        )
    );
    f.switch.0.store(true, Ordering::SeqCst);
    *f.gate.0.lock().unwrap() = Some(AccountRestriction {
        kind: RestrictionKind::PlaySuspension,
        ends_at: Some(1_800_000_000),
        reason: RestrictionReason::AbusivePlay,
    });
    let (status, body, _) = f.send(f.request(&user, report())).await;
    assert_eq!(
        (status, body),
        (
            StatusCode::FORBIDDEN,
            json!({"error":"account_restricted","restriction":
                   {"kind":"play_suspension","ends_at":1_800_000_000,"reason":"abusive_play"}})
        )
    );
    *f.gate.0.lock().unwrap() = None;
    let (status, body, _) = f
        .send(f.request(
            &user,
            json!({"v":1,"context":{"kind":"match","match_id":MATCH,"seat":1},"reason":"abusive_play","text":"x"}),
        ))
        .await;
    assert_eq!(
        (status, body),
        (StatusCode::BAD_REQUEST, json!({"error":"malformed"}))
    );
    let (status, body, _) = f
        .send(f.request(
            &user,
            json!({"v":2,"context":{"kind":"match","match_id":MATCH,"seat":1},"reason":"abusive_play"}),
        ))
        .await;
    assert_eq!(
        (status, body),
        (
            StatusCode::BAD_REQUEST,
            json!({"error":"unsupported_version"})
        )
    );
}

#[tokio::test]
async fn a_report_needs_a_signed_in_browser_from_the_site_and_plain_json() {
    let f = Fixture::new();
    let user = f.user();
    let mut stranger = f.request(&user, report());
    stranger
        .headers_mut()
        .insert(header::ORIGIN, "https://other.example".parse().unwrap());
    let mut forged = f.request(&user, report());
    forged
        .headers_mut()
        .insert("x-liar-csrf", "forged".parse().unwrap());
    let mut signed_out = f.request(&user, report());
    signed_out.headers_mut().insert(
        header::COOKIE,
        format!("{BROWSER_COOKIE}={}", user.browser.expose().as_str())
            .parse()
            .unwrap(),
    );
    signed_out.headers_mut().insert(
        "x-liar-csrf",
        f.security
            .csrf(&user.browser, None, f.clock.now())
            .unwrap()
            .parse()
            .unwrap(),
    );
    let mut query = f.request(&user, report());
    *query.uri_mut() = "/api/v2/reports?x=1".parse().unwrap();
    let mut text = f.request(&user, report());
    text.headers_mut()
        .insert(header::CONTENT_TYPE, "text/plain".parse().unwrap());
    let expired = f.user();
    f.sessions
        .0
        .lock()
        .unwrap()
        .get_mut(&expired.token.hash())
        .unwrap()
        .expires_at = 17999;
    for (request, status, code) in [
        (stranger, StatusCode::FORBIDDEN, "forbidden"),
        (forged, StatusCode::FORBIDDEN, "forbidden"),
        (signed_out, StatusCode::UNAUTHORIZED, "unauthorized"),
        (query, StatusCode::BAD_REQUEST, "malformed"),
        (text, StatusCode::BAD_REQUEST, "malformed"),
        (
            f.request(&expired, report()),
            StatusCode::UNAUTHORIZED,
            "unauthorized",
        ),
    ] {
        let (got, body, _) = f.send(request).await;
        assert_eq!((got, body), (status, json!({"error":code})));
    }
    assert!(f.store.filed.lock().unwrap().is_empty());
}

#[tokio::test]
async fn a_burst_from_one_session_is_slowed_before_reaching_storage() {
    let f = Fixture::new();
    let user = f.user();
    let mut answers = Vec::new();
    for _ in 0..6 {
        answers.push(f.send(f.request(&user, report())).await.0);
    }
    assert_eq!(answers[..5], [StatusCode::ACCEPTED; 5]);
    assert_eq!(answers[5], StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(f.store.filed.lock().unwrap().len(), 5);
    f.clock.0.fetch_add(1, Ordering::SeqCst);
    assert_eq!(
        f.send(f.request(&user, report())).await.0,
        StatusCode::ACCEPTED
    );
}
