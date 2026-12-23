use super::*;
use liar_protocol::daily::*;
use liar_server::{daily::*, me::*, online::*};
use serde_json::{Value, json};
use std::sync::{
    Mutex,
    atomic::{AtomicI64, Ordering},
};
const NOW: i64 = 1_791_331_260;
#[path = "daily_timing_http.rs"]
mod timing_http;
struct Clock(AtomicI64);
impl liar_server::online::MatchClock for Clock {
    fn now_ms(&self) -> u64 {
        ((self.0.load(Ordering::SeqCst) - NOW).max(0) as u64) * 1000
    }
}
impl AuthClock for Clock {
    fn now(&self) -> i64 {
        self.0.load(Ordering::SeqCst)
    }
}
struct Client {
    account: Uuid,
    revision: Uuid,
    token: SecretToken,
    browser: SecretToken,
}
async fn participant(store: &PgAuthStore) -> Client {
    let token = SecretToken::generate().unwrap();
    let login = store
        .login(super::rights::account_write(
            Provider::Google,
            &Uuid::new_v4().to_string(),
            &token,
            NOW,
        ))
        .await
        .unwrap();
    store
        .nickname(login.account.id, Nickname::parse("Daily Player").unwrap())
        .await
        .unwrap();
    let revision = store.session(token.hash(), NOW).await.unwrap().unwrap().id;
    Client {
        account: login.account.id,
        revision,
        token,
        browser: SecretToken::generate().unwrap(),
    }
}
fn replay() -> Value {
    let fixture: Value = serde_json::from_str(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/fixtures/native-wasm.json"
    )))
    .unwrap();
    fixture["daily"]["replay"].clone()
}
fn body(client: &Client, operation: &str) -> Value {
    if operation == "history" {
        return json!({"v":1,"kind":"daily","opponent":"all"});
    }
    let mut body = json!({"v":1,"account_id":client.account.to_string(),"session_revision":client.revision.to_string()});
    match operation {
        "definition" => {
            body["date"] = json!("2026-10-07");
            body["seed_version"] = json!(1);
        }
        "submit" => {
            body["attempt_id"] = json!(Uuid::new_v4().to_string());
            body["replay"] = replay();
        }
        "own" => body["metadata"] = replay()["metadata"].clone(),
        _ => {
            body["stream"] = json!("daily");
            body["after"] = Value::Null;
        }
    };
    body
}
fn request(
    client: &Client,
    security: &BrowserSecurity,
    path: &str,
    body: Value,
    now: i64,
) -> Request<Body> {
    Request::post(path)
        .header("origin", "https://game.example")
        .header("content-type", "application/json")
        .header(
            "cookie",
            format!(
                "{BROWSER_COOKIE}={}; {SESSION_COOKIE}={}",
                client.browser.expose().as_str(),
                client.token.expose().as_str()
            ),
        )
        .header(
            "x-liar-csrf",
            security
                .csrf(&client.browser, Some(&client.token), now)
                .unwrap(),
        )
        .body(Body::from(body.to_string()))
        .unwrap()
}
async fn response(app: axum::Router, request: Request<Body>) -> (StatusCode, Value) {
    let result = app.oneshot(request).await.unwrap();
    assert_eq!(result.headers()["cache-control"], "no-store");
    (
        result.status(),
        serde_json::from_slice(
            &to_bytes(result.into_body(), MAX_DAILY_REPLAY_BYTES + 4096)
                .await
                .unwrap(),
        )
        .unwrap(),
    )
}

#[tokio::test]
#[ignore = "requires actual PostgreSQL; executed in database CI"]
async fn stored_sealed_time_is_projected_by_real_own_retry_practice_and_owner_history_http() {
    let pool = auth_pool().await;
    let clock = Arc::new(Clock(AtomicI64::new(NOW)));
    let auth = PgAuthStore::new(pool.clone());
    let client = participant(&auth).await;
    let other = participant(&auth).await;
    let daily = Arc::new(PgDailyRepository::new(pool.clone(), clock.clone()));
    let definition =
        PublishedDaily::new("2026-10-07", 1, liar_core::rules::RulesSnapshot::bundled()).unwrap();
    daily.publish(definition.clone()).await.unwrap();
    let evidence = NativeReplayVerifier
        .verify(&definition, &replay().to_string())
        .unwrap();
    let session = DailySession {
        account: client.account,
        hash: client.token.hash(),
    };
    let attempt = Uuid::new_v4();
    let time = super::daily::timing::sealed(session, attempt, &evidence, 9000);
    daily
        .submit_timed(session, attempt, &evidence, &time)
        .await
        .unwrap();
    let security = Arc::new(BrowserSecurity::new("https://game.example", [120; 32]).unwrap());
    let sessions = Arc::new(PgSessionReader::new(auth, clock.clone()));
    let me_workers = MeWorkers::default();
    let app = daily_router(
        daily,
        BoundedReplayVerifier::new(Arc::new(NativeReplayVerifier)),
        sessions.clone(),
        security.clone(),
        DailyAuthentication::new(
            Arc::new(
                DailyTicketRegistry::new(64, AuthorityRegistry::new(64).unwrap(), clock.clone())
                    .unwrap(),
            ),
            clock.clone(),
        ),
        liar_server::daily::DailyGates {
            sanctions: Arc::new(liar_server::sanctions::PgSanctionGate::new(pool.clone())),
            admission: Arc::new(liar_server::admission::ServiceControl::fixed(
                liar_server::admission::ServiceSnapshot::open(),
                Arc::new(liar_server::auth::SystemAuthClock),
            )),
        },
        4,
    )
    .unwrap()
    .merge(
        me_router(
            Arc::new(PgMeReader::with_workers(
                pool.clone(),
                clock.clone(),
                me_workers.clone(),
            )),
            sessions,
            security.clone(),
            MeAuthentication {
                authorities: AuthorityRegistry::new(64).unwrap(),
                clock: clock.clone(),
                workers: me_workers.clone(),
            },
            4,
        )
        .unwrap(),
    );
    for operation in ["own", "submit"] {
        let mut input = body(&client, operation);
        if operation == "submit" {
            input["attempt_id"] = json!(attempt.to_string());
        }
        let (status, value) = response(
            app.clone(),
            request(
                &client,
                &security,
                &format!("/api/v1/daily/{operation}"),
                input,
                NOW,
            ),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(value["trust"], "verified_time");
        assert_eq!(value["receipt"]["verified_elapsed_ms"], 9000);
    }
    let (status, practice) = response(
        app.clone(),
        request(
            &client,
            &security,
            "/api/v1/daily/submit",
            body(&client, "submit"),
            NOW,
        ),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(practice["disposition"], "practice");
    assert_eq!(practice["trust"], "verified_time");
    for (owner, expected) in [(&client, 1), (&other, 0)] {
        let (status, page) = response(
            app.clone(),
            request(
                owner,
                &security,
                "/api/v1/me/history",
                body(owner, "history"),
                NOW,
            ),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(page["items"].as_array().unwrap().len(), expected);
        if expected == 1 {
            assert_eq!(page["items"][0]["entry"]["verified_elapsed_ms"], 9000);
        }
    }
    close_auth_pool(pool).await;
}
#[tokio::test]
#[ignore = "requires actual PostgreSQL; executed in database CI"]
async fn production_http_native_verifier_pg_first_retry_practice_history_and_erasure_are_connected()
{
    let pool = auth_pool().await;
    let clock = Arc::new(Clock(AtomicI64::new(NOW)));
    let authorities = AuthorityRegistry::new(64).unwrap();
    let rights = AuthorityRegistry::new(64).unwrap();
    let store = PgAuthStore::new(pool.clone()).with_invalidations(Arc::new(
        CombinedSessionInvalidator::new(authorities.clone(), rights.clone()),
    ));
    let client = participant(&store).await;
    let other = participant(&store).await;
    let security = Arc::new(BrowserSecurity::new("https://game.example", [116; 32]).unwrap());
    let sessions = Arc::new(PgSessionReader::new(store.clone(), clock.clone()));
    let me_workers = MeWorkers::default();
    let app = daily_router(
        Arc::new(PgDailyRepository::new(pool.clone(), clock.clone())),
        BoundedReplayVerifier::new(Arc::new(NativeReplayVerifier)),
        sessions.clone(),
        security.clone(),
        DailyAuthentication::new(
            Arc::new(DailyTicketRegistry::new(64, authorities, clock.clone()).unwrap()),
            clock.clone(),
        ),
        liar_server::daily::DailyGates {
            sanctions: Arc::new(liar_server::sanctions::PgSanctionGate::new(pool.clone())),
            admission: Arc::new(liar_server::admission::ServiceControl::fixed(
                liar_server::admission::ServiceSnapshot::open(),
                Arc::new(liar_server::auth::SystemAuthClock),
            )),
        },
        4,
    )
    .unwrap()
    .merge(
        me_router(
            Arc::new(PgMeReader::with_workers(
                pool.clone(),
                clock.clone(),
                me_workers.clone(),
            )),
            sessions,
            security.clone(),
            MeAuthentication {
                authorities: rights,
                clock: clock.clone(),
                workers: me_workers.clone(),
            },
            4,
        )
        .unwrap(),
    );
    let call = |client: &Client, operation: &str, body: Value| {
        request(
            client,
            &security,
            &format!("/api/v1/daily/{operation}"),
            body,
            clock.now(),
        )
    };
    let (status, definition) = response(
        app.clone(),
        call(&client, "definition", body(&client, "definition")),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(definition["metadata"], replay()["metadata"]);
    assert!(
        response(app.clone(), call(&client, "own", body(&client, "own")))
            .await
            .1["receipt"]
            .is_null()
    );
    let submission = body(&client, "submit");
    let (status, first) = response(app.clone(), call(&client, "submit", submission.clone())).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(first["disposition"], "official");
    assert_eq!(first["trust"], "verified_completion");
    assert_eq!(
        response(app.clone(), call(&client, "submit", submission.clone())).await,
        (StatusCode::OK, first.clone())
    );
    let mut conflict = submission.clone();
    conflict["replay"]["final_time_ms"] = json!(u32::MAX);
    assert_eq!(
        response(app.clone(), call(&client, "submit", conflict))
            .await
            .0,
        StatusCode::CONFLICT
    );
    let practice = response(
        app.clone(),
        call(&client, "submit", body(&client, "submit")),
    )
    .await;
    assert_eq!(practice.0, StatusCode::OK);
    assert_eq!(practice.1["receipt"], first["receipt"]);
    assert_eq!(practice.1["disposition"], "practice");
    assert_eq!(
        response(app.clone(), call(&client, "own", body(&client, "own")))
            .await
            .1["receipt"],
        first["receipt"]
    );
    assert!(
        response(app.clone(), call(&other, "own", body(&other, "own")))
            .await
            .1["receipt"]
            .is_null()
    );
    let page = response(
        app.clone(),
        request(
            &client,
            &security,
            "/api/v1/me/history",
            body(&client, "history"),
            clock.now(),
        ),
    )
    .await;
    assert_eq!(page.0, StatusCode::OK);
    assert_eq!(page.1["items"].as_array().unwrap().len(), 1);
    assert_eq!(
        page.1["items"][0]["entry"]["completion_id"],
        first["receipt"]["completion_id"]
    );
    for path in [
        "/api/v1/me/export",
        "/api/v1/me/games/export",
        "/api/v1/me/games/replay",
    ] {
        let response = app
            .clone()
            .oneshot(request(&client, &security, path, json!({}), clock.now()))
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::NOT_FOUND);
    }
    let rows: i64 = sqlx::query_scalar("SELECT count(*) FROM daily_completions")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(rows, 1);
    store
        .erase_authorized(SessionAuthority {
            account: client.account,
            hash: client.token.hash(),
            now: NOW,
        })
        .await
        .unwrap();
    assert_eq!(
        response(app.clone(), call(&client, "submit", submission))
            .await
            .0,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM daily_completions")
            .fetch_one(&pool)
            .await
            .unwrap(),
        0
    );
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM auth_accounts WHERE id=$1")
            .bind(client.account)
            .fetch_one(&pool)
            .await
            .unwrap(),
        0
    );
    close_auth_pool(pool).await;
}
struct GatedVerifier {
    entered: tokio::sync::mpsc::UnboundedSender<()>,
    released: Mutex<std::sync::mpsc::Receiver<()>>,
}
impl ReplayVerifier for GatedVerifier {
    fn verify(
        &self,
        definition: &PublishedDaily,
        source: &str,
    ) -> Result<ReplayEvidence, ReplayError> {
        self.entered.send(()).unwrap();
        self.released
            .lock()
            .unwrap()
            .recv_timeout(Duration::from_secs(3))
            .unwrap();
        NativeReplayVerifier.verify(definition, source)
    }
}
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "requires actual PostgreSQL; executed in database CI"]
async fn actual_logout_or_erasure_while_native_worker_is_live_cannot_restore_a_completion() {
    let pool = auth_pool().await;
    for (erase, timed) in [(false, false), (true, false), (false, true), (true, true)] {
        let clock = Arc::new(Clock(AtomicI64::new(NOW)));
        let authorities = AuthorityRegistry::new(64).unwrap();
        let tickets = Arc::new(DailyTicketRegistry::new(64, authorities, clock.clone()).unwrap());
        let store = PgAuthStore::new(pool.clone()).with_invalidations(tickets.clone());
        let client = participant(&store).await;
        let security = Arc::new(BrowserSecurity::new("https://game.example", [116; 32]).unwrap());
        let (entered, mut started) = tokio::sync::mpsc::unbounded_channel();
        let (released, receiver) = std::sync::mpsc::channel();
        let app = daily_router(
            Arc::new(PgDailyRepository::new(pool.clone(), clock.clone())),
            BoundedReplayVerifier::new(Arc::new(GatedVerifier {
                entered,
                released: Mutex::new(receiver),
            })),
            Arc::new(PgSessionReader::new(store.clone(), clock.clone())),
            security.clone(),
            DailyAuthentication::new(tickets, clock.clone()),
            liar_server::daily::DailyGates {
                sanctions: Arc::new(liar_server::sanctions::PgSanctionGate::new(pool.clone())),
                admission: Arc::new(liar_server::admission::ServiceControl::fixed(
                    liar_server::admission::ServiceSnapshot::open(),
                    Arc::new(liar_server::auth::SystemAuthClock),
                )),
            },
            4,
        )
        .unwrap();
        let mut submission = body(&client, "submit");
        let path = if timed {
            let mut start = json!({"v":1,"account_id":client.account.to_string(),"session_revision":client.revision.to_string(),"attempt_id":submission["attempt_id"]});
            let (status, grant) = response(
                app.clone(),
                request(&client, &security, "/api/v1/daily/start", start.take(), NOW),
            )
            .await;
            assert_eq!(status, StatusCode::OK);
            clock.0.store(NOW + 12, Ordering::SeqCst);
            submission["ticket_id"] = grant["ticket_id"].clone();
            "/api/v1/daily/submit-timed"
        } else {
            "/api/v1/daily/submit"
        };
        let req = request(&client, &security, path, submission.clone(), clock.now());
        let task = tokio::spawn(response(app.clone(), req));
        tokio::time::timeout(Duration::from_secs(2), started.recv())
            .await
            .unwrap()
            .unwrap();
        if erase {
            store
                .erase_authorized(SessionAuthority {
                    account: client.account,
                    hash: client.token.hash(),
                    now: clock.now(),
                })
                .await
                .unwrap();
        } else {
            store.logout(client.token.hash()).await.unwrap();
        }
        released.send(()).unwrap();
        assert_eq!(task.await.unwrap().0, StatusCode::UNAUTHORIZED);
        // A second request sees the actual PG session absence even after the worker exits.
        assert_eq!(
            response(
                app,
                request(&client, &security, path, submission, clock.now())
            )
            .await
            .0,
            StatusCode::UNAUTHORIZED
        );
        assert_eq!(
            sqlx::query_scalar::<_, i64>(
                "SELECT count(*) FROM daily_completions WHERE account_id=$1"
            )
            .bind(client.account)
            .fetch_one(&pool)
            .await
            .unwrap(),
            0
        );
    }
    close_auth_pool(pool).await;
}
