use axum::{
    body::{Body, Bytes, to_bytes},
    http::{Request, Response, StatusCode},
};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use liar_ops_protocol::{
    live::{
        Admission, LiveMatch, LiveMatchKind, LiveMatches, LiveRoom, LiveRoomPhase, LiveRooms,
        LiveSeat, LiveSnapshot, SeatConnection,
    },
    signing::{OpsKeys, Request as Signed},
};
use liar_protocol::online::OnlineError;
use liar_server::{
    auth::AuthClock,
    operations::{
        BODY_LIMIT, LiveSource, MAX_CONCURRENT, OpsConfigError, load_ops_config, ops_router,
    },
};
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    convert::Infallible,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
use tower::ServiceExt;
use uuid::Uuid;

const NOW: i64 = 1_800_000_000;
const ROOM: &str = "0d6f1c2e-3b4a-4c5d-8e6f-7a8b9c0d1e2f";

struct Clock;
impl AuthClock for Clock {
    fn now(&self) -> i64 {
        NOW
    }
}

#[derive(Default)]
struct Source {
    cursors: Mutex<Vec<Option<Uuid>>>,
    broken: bool,
}

fn snapshot() -> LiveSnapshot {
    LiveSnapshot {
        observed_at: NOW,
        ready: true,
        admission: Admission::Open,
        duel_matches: 1,
        bot_matches: 2,
        race_matches: 3,
        preparing_races: 0,
        connections: 9,
        connection_limit: 32,
        queued: 1,
        invite_rooms: 0,
        waiting_rooms: 4,
        playing_rooms: 1,
        ready_boards: 3,
        board_limit: 4,
    }
}

impl LiveSource for Source {
    fn snapshot(&self) -> Result<LiveSnapshot, OnlineError> {
        if self.broken {
            return Err(OnlineError::Unavailable);
        }
        Ok(snapshot())
    }
    fn rooms(&self, after: Option<Uuid>) -> Result<LiveRooms, OnlineError> {
        self.cursors.lock().unwrap().push(after);
        Ok(LiveRooms {
            rooms: vec![LiveRoom {
                room_id: ROOM.into(),
                public: false,
                title: "Room".into(),
                capacity: 4,
                members: 2,
                phase: LiveRoomPhase::Waiting,
                host_nickname: "Host".into(),
                closing: false,
            }],
            next: None,
        })
    }
    fn matches(&self, after: Option<Uuid>) -> Result<LiveMatches, OnlineError> {
        self.cursors.lock().unwrap().push(after);
        Ok(LiveMatches {
            matches: vec![LiveMatch {
                match_id: ROOM.into(),
                kind: LiveMatchKind::Bot,
                elapsed_seconds: 5,
                accounts: vec![Some(ROOM.into()), None],
                safe_cells: Some(381),
                seats: vec![
                    LiveSeat {
                        opened_safe: 12,
                        connection: SeatConnection::Reconnecting,
                    },
                    LiveSeat {
                        opened_safe: 30,
                        connection: SeatConnection::Connected,
                    },
                ],
            }],
            next: None,
        })
    }
}

fn key_file(byte: u8) -> String {
    format!(
        r#"{{"current":1,"keys":[{{"version":1,"key":"{}"}}]}}"#,
        URL_SAFE_NO_PAD.encode([byte; 32])
    )
}

fn keys() -> Arc<OpsKeys> {
    Arc::new(OpsKeys::parse(&key_file(7)).unwrap())
}

fn router(source: Arc<Source>) -> axum::Router {
    ops_router(source, keys(), Arc::new(Clock))
}

fn signed(by: &OpsKeys, method: &str, target: &str, issued_at: i64, body: Body) -> Request<Body> {
    let signature = by
        .sign(
            Signed {
                method,
                target,
                body: b"",
            },
            issued_at,
            &Uuid::new_v4().to_string(),
        )
        .unwrap();
    let mut request = Request::builder().method(method).uri(target);
    for (name, value) in signature.headers() {
        request = request.header(name, value);
    }
    request.body(body).unwrap()
}

fn get(target: &str) -> Request<Body> {
    signed(&keys(), "GET", target, NOW, Body::empty())
}

async fn json(response: Response<Body>) -> (StatusCode, Option<String>, Value) {
    let status = response.status();
    let cache = response
        .headers()
        .get("cache-control")
        .map(|value| value.to_str().unwrap().to_owned());
    let body = to_bytes(response.into_body(), 1 << 20).await.unwrap();
    (status, cache, serde_json::from_slice(&body).unwrap())
}

async fn call(source: &Arc<Source>, request: Request<Body>) -> (StatusCode, Value) {
    let (status, cache, body) = json(router(source.clone()).oneshot(request).await.unwrap()).await;
    assert_eq!(cache.as_deref(), Some("no-store"));
    (status, body)
}

#[tokio::test]
async fn only_a_request_signed_with_a_listed_key_and_a_fresh_time_is_answered() {
    let source = Arc::new(Source::default());
    let (status, body) = call(&source, get("/ops/v1/live")).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body, serde_json::to_value(snapshot()).unwrap());

    let other = OpsKeys::parse(&key_file(8)).unwrap();
    let mut tampered = get("/ops/v1/live");
    *tampered.uri_mut() = "/ops/v1/rooms".parse().unwrap();
    let mut doubled = get("/ops/v1/live");
    let copy = doubled.headers()["x-ops-signature"].clone();
    doubled.headers_mut().append("x-ops-signature", copy);
    for request in [
        Request::builder()
            .uri("/ops/v1/live")
            .body(Body::empty())
            .unwrap(),
        signed(&other, "GET", "/ops/v1/live", NOW, Body::empty()),
        signed(&keys(), "GET", "/ops/v1/live", NOW - 31, Body::empty()),
        signed(&keys(), "GET", "/ops/v1/live", NOW + 31, Body::empty()),
        tampered,
        doubled,
        // The body is covered too.
        signed(&keys(), "GET", "/ops/v1/live", NOW, Body::from("x")),
        // An unknown path is not even confirmed to be unknown without a signature.
        Request::builder()
            .uri("/ops/v1/commands")
            .body(Body::empty())
            .unwrap(),
    ] {
        assert_eq!(
            call(&source, request).await,
            (StatusCode::UNAUTHORIZED, json!({"code": "unauthorized"}))
        );
    }
    assert_eq!(
        call(&source, get("/ops/v1/commands")).await,
        (StatusCode::NOT_FOUND, json!({"code": "not_found"}))
    );
    assert_eq!(
        call(
            &source,
            signed(&keys(), "POST", "/ops/v1/live", NOW, Body::empty())
        )
        .await,
        (
            StatusCode::METHOD_NOT_ALLOWED,
            json!({"code": "method_not_allowed"})
        )
    );
    assert!(source.cursors.lock().unwrap().is_empty());
}

#[tokio::test]
async fn pages_take_only_a_canonical_room_or_match_id_as_cursor() {
    let source = Arc::new(Source::default());
    let (status, rooms) = call(&source, get("/ops/v1/rooms")).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(rooms["rooms"][0]["host_nickname"], "Host");
    assert!(!rooms.to_string().contains("code"));
    let (status, matches) =
        call(&source, get(&format!("/ops/v1/matches/live?cursor={ROOM}"))).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(matches["matches"][0]["accounts"], json!([ROOM, null]));
    assert_eq!(matches["matches"][0]["safe_cells"], json!(381));
    assert_eq!(
        matches["matches"][0]["seats"],
        json!([{"opened_safe": 12, "connection": "reconnecting"},
               {"opened_safe": 30, "connection": "connected"}])
    );
    assert_eq!(
        *source.cursors.lock().unwrap(),
        [None, Some(Uuid::parse_str(ROOM).unwrap())]
    );
    for target in [
        format!("/ops/v1/rooms?cursor={}", ROOM.to_uppercase()),
        format!("/ops/v1/rooms?cursor={}", Uuid::nil()),
        "/ops/v1/rooms?cursor=abc".into(),
        format!("/ops/v1/matches/live?cursor={ROOM}&limit=500"),
        format!("/ops/v1/matches/live?cursor={ROOM}&cursor={ROOM}"),
    ] {
        assert_eq!(
            call(&source, get(&target)).await,
            (StatusCode::BAD_REQUEST, json!({"code": "malformed"})),
            "{target}"
        );
    }
    assert_eq!(source.cursors.lock().unwrap().len(), 2);
}

#[tokio::test]
async fn a_failing_source_is_unavailable_and_never_reported_as_zero() {
    let source = Arc::new(Source {
        broken: true,
        ..Source::default()
    });
    assert_eq!(
        call(&source, get("/ops/v1/live")).await,
        (
            StatusCode::SERVICE_UNAVAILABLE,
            json!({"code": "unavailable"})
        )
    );
}

fn stalled() -> Body {
    Body::from_stream(futures_util::stream::pending::<Result<Bytes, Infallible>>())
}

#[tokio::test]
async fn large_bodies_extra_requests_and_stalled_requests_are_cut_off() {
    let source = Arc::new(Source::default());
    let large = signed(
        &keys(),
        "GET",
        "/ops/v1/live",
        NOW,
        Body::from(vec![0; BODY_LIMIT + 1]),
    );
    assert_eq!(
        call(&source, large).await,
        (StatusCode::PAYLOAD_TOO_LARGE, json!({"code": "too_large"}))
    );

    let router = router(source.clone());
    let mut held = Vec::new();
    for _ in 0..MAX_CONCURRENT {
        let router = router.clone();
        held.push(tokio::spawn(async move {
            let started = Instant::now();
            let response = router
                .oneshot(signed(&keys(), "GET", "/ops/v1/live", NOW, stalled()))
                .await
                .unwrap();
            (started.elapsed(), json(response).await)
        }));
    }
    tokio::time::sleep(Duration::from_millis(100)).await;
    let started = Instant::now();
    let refused = json(router.clone().oneshot(get("/ops/v1/live")).await.unwrap()).await;
    assert!(
        started.elapsed() < Duration::from_millis(200),
        "refused at once"
    );
    assert_eq!(
        (refused.0, refused.2),
        (StatusCode::SERVICE_UNAVAILABLE, json!({"code": "busy"}))
    );
    for request in held {
        let (elapsed, (status, _, body)) = request.await.unwrap();
        assert!(elapsed >= Duration::from_millis(1900) && elapsed < Duration::from_secs(4));
        assert_eq!(
            (status, body),
            (StatusCode::SERVICE_UNAVAILABLE, json!({"code": "timeout"}))
        );
    }
    let (status, _, _) = json(router.oneshot(get("/ops/v1/live")).await.unwrap()).await;
    assert_eq!(status, StatusCode::OK, "slots come back after a timeout");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_flood_of_operator_requests_leaves_the_public_server_responsive() {
    let ops = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let public = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let (ops_address, public_address) = (ops.local_addr().unwrap(), public.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(ops, router(Arc::new(Source::default()))).await });
    tokio::spawn(async move { axum::serve(public, liar_server::app(None)).await });
    let client = reqwest::Client::new();
    let mut flood = Vec::new();
    // Fifty connections sending eight each stay within the OS accept backlog.
    for worker in 0..50 {
        let client = client.clone();
        flood.push(tokio::spawn(async move {
            let mut statuses = Vec::new();
            for index in 0..8 {
                let target = "/ops/v1/live";
                let mut request = client.get(format!("http://{ops_address}{target}"));
                if (worker + index) % 2 == 0 {
                    let signature = keys()
                        .sign(
                            Signed {
                                method: "GET",
                                target,
                                body: b"",
                            },
                            NOW,
                            &Uuid::new_v4().to_string(),
                        )
                        .unwrap();
                    for (name, value) in signature.headers() {
                        request = request.header(name, value);
                    }
                }
                statuses.push(request.send().await.unwrap().status().as_u16());
            }
            statuses
        }));
    }
    let mut slowest = Duration::ZERO;
    for _ in 0..20 {
        let started = Instant::now();
        let response = client
            .get(format!("http://{public_address}/health/live"))
            .send()
            .await
            .unwrap();
        assert_eq!(response.status(), 200);
        slowest = slowest.max(started.elapsed());
    }
    assert!(slowest < Duration::from_millis(500), "{slowest:?}");
    let mut seen = HashMap::new();
    for request in flood {
        for status in request.await.unwrap() {
            *seen.entry(status).or_insert(0) += 1;
        }
    }
    // Unsigned requests are refused or shed; only signed ones can succeed.
    assert!(seen.get(&200).copied().unwrap_or(0) <= 200, "{seen:?}");
    assert!(seen.get(&401).copied().unwrap_or(0) > 0, "{seen:?}");
    assert!(
        seen.keys().all(|status| [200, 401, 503].contains(status)),
        "{seen:?}"
    );
}

fn settings(values: &[(&str, &str)]) -> impl Fn(&str) -> Option<String> {
    let values: HashMap<String, String> = values
        .iter()
        .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
        .collect();
    move |name| values.get(name).cloned()
}

#[test]
fn the_listener_opens_with_both_settings_or_neither() {
    assert!(load_ops_config(settings(&[])).unwrap().is_none());
    let keys = key_file(7);
    let config = load_ops_config(settings(&[
        ("LIAR_OPS_BIND", "ops-listener:3100"),
        ("LIAR_OPS_KEYS", &keys),
    ]))
    .unwrap()
    .unwrap();
    assert_eq!(
        (config.bind.as_str(), config.keys.versions()),
        ("ops-listener:3100", vec![1])
    );
    assert!(!format!("{config:?}").contains(&URL_SAFE_NO_PAD.encode([7u8; 32])));
    let long = format!("{}:3100", "a".repeat(255));
    for values in [
        vec![("LIAR_OPS_BIND", "ops-listener:3100")],
        vec![("LIAR_OPS_KEYS", keys.as_str())],
        vec![("LIAR_OPS_BIND", "ops-listener"), ("LIAR_OPS_KEYS", &keys)],
        vec![("LIAR_OPS_BIND", ":3100"), ("LIAR_OPS_KEYS", &keys)],
        vec![
            ("LIAR_OPS_BIND", "ops-listener:0"),
            ("LIAR_OPS_KEYS", &keys),
        ],
        vec![("LIAR_OPS_BIND", &long), ("LIAR_OPS_KEYS", &keys)],
        vec![
            ("LIAR_OPS_BIND", "ops-listener:3100"),
            ("LIAR_OPS_KEYS", "{}"),
        ],
    ] {
        assert_eq!(
            load_ops_config(settings(&values)).unwrap_err(),
            OpsConfigError
        );
    }
}
