//! TS48: the game server's live state, asked over its private listener with signed requests.
mod support;
use axum::{
    Router,
    extract::{Request, State},
    http::{StatusCode, header},
    response::{IntoResponse, Response},
};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use liar_admin_server::{infra::HttpLiveFeed, ports::Clock};
use liar_ops_protocol::signing::{
    ISSUED_AT_HEADER, KEY_HEADER, OpsKeys, Presented, REQUEST_ID_HEADER, Request as Signed,
    SIGNATURE_HEADER,
};
use serde_json::{Value, json};
use sqlx::PgPool;
use std::{
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
use support::*;
use url::Url;
use uuid::Uuid;

const NOW: i64 = 1_800_000_000;
const MATCH: &str = "1b2c3d4e-5f60-4a71-8b82-93a4b5c6d7e8";
const RACE: &str = "2c3d4e5f-6071-4b82-9c93-a4b5c6d7e8f9";
const ROOM: &str = "3d4e5f60-7182-4c93-8da4-b5c6d7e8f9a0";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mode {
    Healthy,
    Down,
    Huge,
    Redirect,
    Slow,
    Garbage,
    ForeignIds,
}

struct Stub {
    mode: Mutex<Mode>,
    keys: OpsKeys,
    seen: Mutex<Vec<String>>,
    accounts: Mutex<Vec<Option<String>>>,
    /// Another server that answers anything; a followed redirect would reach it.
    trap: String,
    trapped: Arc<Mutex<usize>>,
}

struct Fixed;
impl Clock for Fixed {
    fn now(&self) -> i64 {
        NOW
    }
}

fn key_file() -> String {
    format!(
        r#"{{"current":1,"keys":[{{"version":1,"key":"{}"}}]}}"#,
        URL_SAFE_NO_PAD.encode([3; 32])
    )
}

fn snapshot(observed_at: i64) -> Value {
    json!({
        "observed_at": observed_at, "ready": true, "admission": "open",
        "duel_matches": 1, "bot_matches": 0, "race_matches": 1, "preparing_races": 0,
        "connections": 5, "connection_limit": 32, "queued": 2, "invite_rooms": 0,
        "waiting_rooms": 3, "playing_rooms": 1, "ready_boards": 4, "board_limit": 4
    })
}

/// Answers only what a correctly signed request asks, like the real listener.
async fn answer(State(stub): State<Arc<Stub>>, request: Request) -> Response {
    let target = request.uri().path_and_query().unwrap().as_str().to_owned();
    // Checked in a block of its own: the request is not borrowed across an await.
    let verified = {
        let header = |name| {
            request
                .headers()
                .get(name)
                .and_then(|value| value.to_str().ok())
        };
        stub.keys.verify(
            Signed {
                method: request.method().as_str(),
                target: &target,
                body: b"",
            },
            Presented {
                key: header(KEY_HEADER),
                issued_at: header(ISSUED_AT_HEADER),
                request_id: header(REQUEST_ID_HEADER),
                signature: header(SIGNATURE_HEADER),
            },
            NOW,
        )
    };
    if verified.is_err() {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    stub.seen.lock().unwrap().push(target.clone());
    let mode = *stub.mode.lock().unwrap();
    let path = target.split('?').next().unwrap();
    match mode {
        Mode::Down => return StatusCode::SERVICE_UNAVAILABLE.into_response(),
        Mode::Redirect => {
            return (
                StatusCode::FOUND,
                [(header::LOCATION, format!("{}/ops/v1/live", stub.trap))],
            )
                .into_response();
        }
        Mode::Garbage => return "not json".into_response(),
        Mode::Huge => {
            let title = "x".repeat(300 * 1024);
            return axum::Json(json!({"rooms": [{"title": title}], "next": null})).into_response();
        }
        Mode::Slow => tokio::time::sleep(Duration::from_secs(3)).await,
        Mode::Healthy | Mode::ForeignIds => {}
    }
    let body = match path {
        "/ops/v1/live" => snapshot(NOW - 4),
        "/ops/v1/rooms" => json!({"rooms": [{
            "room_id": ROOM, "public": false, "title": "Friends", "capacity": 4,
            "members": 2, "phase": "countdown", "host_nickname": "Host", "closing": true
        }], "next": ROOM}),
        _ => {
            let mut duel = stub.accounts.lock().unwrap().clone();
            let race: Vec<_> = duel.iter().take(1).cloned().collect();
            if mode == Mode::ForeignIds {
                duel[0] = Some("../../accounts".into());
            }
            let seats: Vec<_> = (0..duel.len())
                .map(|seat| {
                    let connection = ["connected", "reconnecting", "left"][seat % 3];
                    json!({"opened_safe": seat * 10, "connection": connection})
                })
                .collect();
            // The race comes as a game server from before #278 sends it.
            json!({"matches": [
                {"match_id": MATCH, "kind": "bot", "elapsed_seconds": 75, "accounts": duel,
                 "safe_cells": 381, "seats": seats},
                {"match_id": RACE, "kind": "race", "elapsed_seconds": 9, "accounts": race},
            ], "next": null})
        }
    };
    axum::Json(body).into_response()
}

async fn listener() -> (Arc<Stub>, Url) {
    let trapped = Arc::new(Mutex::new(0));
    let trap = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let trap_url = format!("http://{}", trap.local_addr().unwrap());
    let hits = trapped.clone();
    let trap_app = Router::new().fallback(async move || {
        *hits.lock().unwrap() += 1;
        axum::Json(snapshot(NOW))
    });
    tokio::spawn(async move { axum::serve(trap, trap_app).await });
    let stub = Arc::new(Stub {
        mode: Mutex::new(Mode::Healthy),
        keys: OpsKeys::parse(&key_file()).unwrap(),
        seen: Mutex::new(Vec::new()),
        accounts: Mutex::new(Vec::new()),
        trap: trap_url,
        trapped,
    });
    let socket = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = Url::parse(&format!("http://{}", socket.local_addr().unwrap())).unwrap();
    let app = Router::new().fallback(answer).with_state(stub.clone());
    tokio::spawn(async move { axum::serve(socket, app).await });
    (stub, url)
}

async fn harness() -> (Harness, Arc<Stub>) {
    let (stub, url) = listener().await;
    let feed =
        HttpLiveFeed::new(url, OpsKeys::parse(&key_file()).unwrap(), Arc::new(Fixed)).unwrap();
    (Harness::with_live(Arc::new(feed)).await, stub)
}

async fn activate(root: &PgPool) {
    sqlx::raw_sql("INSERT INTO service_recovery_control SELECT true,'active',oid::bigint,'public'::regnamespace::oid::bigint,gen_random_uuid(),0 FROM pg_database WHERE datname=current_database()")
        .execute(root)
        .await
        .unwrap();
}

async fn account(root: &PgPool, nickname: Option<&str>) -> Uuid {
    let id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO auth_accounts(id,nickname,created_at,last_seen_at) VALUES($1,$2,now(),now())",
    )
    .bind(id)
    .bind(nickname)
    .execute(root)
    .await
    .unwrap();
    id
}

async fn read(harness: &Harness, browser: &mut Browser, path: &str) -> Reply {
    harness.clock.advance(1);
    browser.get(path).await
}

#[tokio::test]
#[ignore = "requires real PostgreSQL; executed in database CI"]
async fn the_dashboard_shows_live_counts_then_an_outage_since_the_last_observation() {
    let (harness, stub) = harness().await;
    let mut owner = harness.owner().await;
    let mut viewer = harness.member(&mut owner, "viewer").await;

    let dashboard = read(&harness, &mut viewer, "/api/dashboard").await.ok();
    assert_eq!(
        dashboard["live"],
        json!({"state": "available", "observed_at": NOW - 4, "snapshot": snapshot(NOW - 4)})
    );
    assert_eq!(dashboard["recovery"], "quarantined");
    assert_eq!(stub.seen.lock().unwrap().as_slice(), ["/ops/v1/live"]);

    *stub.mode.lock().unwrap() = Mode::Down;
    let dashboard = read(&harness, &mut viewer, "/api/dashboard").await.ok();
    assert_eq!(
        dashboard["live"],
        json!({"state": "unavailable", "observed_at": NOW - 4, "snapshot": null}),
        "an outage shows since when, never the old numbers"
    );
    // The views are still read while the game server is away.
    assert_eq!(dashboard["recovery"], "quarantined");
    assert!(dashboard["weekly"].is_array());

    let (fresh, down) = harness_down().await;
    let mut owner = fresh.owner().await;
    let dashboard = read(&fresh, &mut owner, "/api/dashboard").await.ok();
    assert_eq!(
        dashboard["live"],
        json!({"state": "unavailable", "observed_at": null, "snapshot": null})
    );
    assert!(down.seen.lock().unwrap().len() == 1);
    fresh.close().await;
    harness.close().await;
}

async fn harness_down() -> (Harness, Arc<Stub>) {
    let (harness, stub) = harness().await;
    *stub.mode.lock().unwrap() = Mode::Down;
    (harness, stub)
}

#[tokio::test]
#[ignore = "requires real PostgreSQL; executed in database CI"]
async fn live_lists_name_their_players_and_close_during_a_recovery() {
    let (harness, stub) = harness().await;
    let mut owner = harness.owner().await;
    let mut viewer = harness.member(&mut owner, "viewer").await;
    read(&harness, &mut viewer, "/api/live/rooms")
        .await
        .error(423, "quarantined");
    assert!(stub.seen.lock().unwrap().is_empty(), "not even asked");

    activate(&harness.root).await;
    let named = account(&harness.root, Some("Alice")).await;
    let unnamed = account(&harness.root, None).await;
    let deleted = Uuid::new_v4();
    *stub.accounts.lock().unwrap() = vec![
        Some(named.to_string()),
        None,
        Some(unnamed.to_string()),
        Some(deleted.to_string()),
    ];

    let rooms = read(
        &harness,
        &mut viewer,
        &format!("/api/live/rooms?cursor={ROOM}"),
    )
    .await
    .ok();
    assert_eq!(rooms["rooms"][0]["host_nickname"], "Host");
    assert_eq!(rooms["rooms"][0]["closing"], true);
    assert_eq!(rooms["next"], ROOM);

    let matches = read(&harness, &mut viewer, "/api/live/matches").await.ok();
    assert_eq!(
        matches,
        json!({"matches": [
            {"match_id": MATCH, "kind": "bot", "elapsed_seconds": 75, "safe_cells": 381, "participants": [
                {"account_id": named, "nickname": "Alice", "opened_safe": 0, "connection": "connected"},
                {"account_id": null, "nickname": null, "opened_safe": 10, "connection": "reconnecting"},
                {"account_id": unnamed, "nickname": null, "opened_safe": 20, "connection": "left"},
                {"account_id": deleted, "nickname": null, "opened_safe": 30, "connection": "connected"},
            ]},
            {"match_id": RACE, "kind": "race", "elapsed_seconds": 9, "safe_cells": null, "participants": [
                {"account_id": named, "nickname": "Alice", "opened_safe": null, "connection": null},
            ]},
        ], "next": null})
    );
    assert_eq!(
        stub.seen.lock().unwrap().as_slice(),
        [
            format!("/ops/v1/rooms?cursor={ROOM}"),
            "/ops/v1/matches/live".into()
        ]
    );
    // Looking at who plays now is not a visit to anyone's record.
    assert!(
        harness
            .audit()
            .await
            .iter()
            .all(|(action, ..)| !action.ends_with("viewed"))
    );

    for cursor in [
        ROOM.to_uppercase(),
        Uuid::nil().to_string(),
        "x".into(),
        format!("{ROOM}&limit=9"),
    ] {
        read(
            &harness,
            &mut viewer,
            &format!("/api/live/rooms?cursor={cursor}"),
        )
        .await
        .error(400, "invalid");
    }
    harness.close().await;
}

#[tokio::test]
#[ignore = "requires real PostgreSQL; executed in database CI"]
async fn anything_but_a_prompt_small_signed_answer_is_unavailable() {
    let (harness, stub) = harness().await;
    activate(&harness.root).await;
    let mut owner = harness.owner().await;
    *stub.accounts.lock().unwrap() = vec![Some(Uuid::new_v4().to_string())];
    for mode in [
        Mode::Down,
        Mode::Huge,
        Mode::Redirect,
        Mode::Garbage,
        Mode::ForeignIds,
        Mode::Slow,
    ] {
        *stub.mode.lock().unwrap() = mode;
        let started = Instant::now();
        read(&harness, &mut owner, "/api/live/matches")
            .await
            .error(503, "live_unavailable");
        assert!(started.elapsed() < Duration::from_millis(2900), "{mode:?}");
        if mode != Mode::ForeignIds {
            read(&harness, &mut owner, "/api/live/rooms")
                .await
                .error(503, "live_unavailable");
        }
    }
    // A redirect is never followed to wherever it points.
    assert_eq!(*stub.trapped.lock().unwrap(), 0);

    let other = OpsKeys::parse(&format!(
        r#"{{"current":1,"keys":[{{"version":1,"key":"{}"}}]}}"#,
        URL_SAFE_NO_PAD.encode([4; 32])
    ))
    .unwrap();
    let (stub, url) = listener().await;
    let wrong = HttpLiveFeed::new(url, other, Arc::new(Fixed)).unwrap();
    let refused = Harness::with_live(Arc::new(wrong)).await;
    let mut owner = refused.owner().await;
    let dashboard = read(&refused, &mut owner, "/api/dashboard").await.ok();
    assert_eq!(dashboard["live"]["state"], "unavailable");
    assert!(
        stub.seen.lock().unwrap().is_empty(),
        "a wrong key is refused"
    );
    refused.close().await;
    harness.close().await;
}
