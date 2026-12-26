//! TS49/TS50: the console's sanction and daily record commands, from the operator's request to
//! the signed command the game server receives and the audit rows on either side of it.
//! TS52/TS53: the notice, maintenance and switch commands and the service page (#300).
mod support;
use axum::{
    Router,
    body::to_bytes,
    extract::{Request, State},
    http::StatusCode,
    response::{IntoResponse, Response},
};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use liar_admin_server::{
    application::settle_unconfirmed,
    infra::HttpCommands,
    ports::{Clock, NoLiveFeed},
};
use liar_ops_protocol::{
    commands::{COMMANDS_PATH, CommandRequest},
    signing::{
        ISSUED_AT_HEADER, KEY_HEADER, OpsKeys, Presented, REQUEST_ID_HEADER, Request as Signed,
        SIGNATURE_HEADER,
    },
};
use serde_json::{Value, json};
use sqlx::PgPool;
use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};
use support::*;
use url::Url;
use uuid::Uuid;

/// The game server answers `not_found` for this account, as for one deleted meanwhile.
const GONE: Uuid = Uuid::from_u128(0x6011e);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mode {
    Answer,
    Forbidden,
    Reused,
    Disabled,
    Down,
    /// Applies the command, then the answer is lost on the way back.
    Lost,
    Garbage,
}

struct Stub {
    mode: Mutex<Mode>,
    keys: OpsKeys,
    received: Mutex<Vec<Value>>,
    receipts: Mutex<HashMap<Uuid, Value>>,
}

struct Fixed;
impl Clock for Fixed {
    fn now(&self) -> i64 {
        START
    }
}

fn key_file() -> String {
    format!(
        r#"{{"current":1,"keys":[{{"version":1,"key":"{}"}}]}}"#,
        URL_SAFE_NO_PAD.encode([4; 32])
    )
}

fn failure(status: StatusCode, code: &str) -> Response {
    (status, axum::Json(json!({ "code": code }))).into_response()
}

/// Like the real listener: a correctly signed body, read strictly, one receipt per key.
async fn answer(State(stub): State<Arc<Stub>>, request: Request) -> Response {
    let (parts, body) = request.into_parts();
    let target = parts.uri.path_and_query().unwrap().as_str().to_owned();
    let body = to_bytes(body, 8 * 1024).await.unwrap();
    let header = |name| {
        parts
            .headers
            .get(name)
            .and_then(|value| value.to_str().ok())
    };
    let verified = stub.keys.verify(
        Signed {
            method: parts.method.as_str(),
            target: &target,
            body: &body,
        },
        Presented {
            key: header(KEY_HEADER),
            issued_at: header(ISSUED_AT_HEADER),
            request_id: header(REQUEST_ID_HEADER),
            signature: header(SIGNATURE_HEADER),
        },
        START,
    );
    if verified.is_err() {
        return failure(StatusCode::UNAUTHORIZED, "unauthorized");
    }
    if let Some(key) = target.strip_prefix("/ops/v1/commands/") {
        let key = Uuid::try_parse(key).unwrap();
        return match stub.receipts.lock().unwrap().get(&key) {
            Some(receipt) => axum::Json(receipt.clone()).into_response(),
            None => failure(StatusCode::NOT_FOUND, "not_found"),
        };
    }
    assert_eq!(
        (parts.method.as_str(), target.as_str()),
        ("POST", COMMANDS_PATH)
    );
    let raw: Value = serde_json::from_slice(&body).unwrap();
    let request: CommandRequest = serde_json::from_value(raw.clone()).unwrap();
    stub.received.lock().unwrap().push(raw.clone());
    let mode = *stub.mode.lock().unwrap();
    match mode {
        Mode::Forbidden => return failure(StatusCode::FORBIDDEN, "forbidden"),
        Mode::Reused => return failure(StatusCode::CONFLICT, "command_key_reused"),
        Mode::Disabled => return failure(StatusCode::NOT_FOUND, "not_found"),
        Mode::Down => return failure(StatusCode::SERVICE_UNAVAILABLE, "unavailable"),
        Mode::Garbage => return "not json".into_response(),
        Mode::Answer | Mode::Lost => {}
    }
    let gone = raw["command"]["account_id"] == json!(GONE);
    let receipt = stub
        .receipts
        .lock()
        .unwrap()
        .entry(request.command_key)
        .or_insert_with(|| {
            json!({
                "command_key": request.command_key,
                "kind": raw["command"]["kind"],
                "result": if gone { "not_found" } else { "applied" },
                "result_ref": if gone { None } else { Some(Uuid::new_v4()) },
                "accepted_at": START,
            })
        })
        .clone();
    if mode == Mode::Lost {
        return failure(StatusCode::SERVICE_UNAVAILABLE, "unavailable");
    }
    axum::Json(receipt).into_response()
}

async fn harness() -> (Harness, Arc<Stub>, Arc<HttpCommands>) {
    let stub = Arc::new(Stub {
        mode: Mutex::new(Mode::Answer),
        keys: OpsKeys::parse(&key_file()).unwrap(),
        received: Mutex::new(Vec::new()),
        receipts: Mutex::new(HashMap::new()),
    });
    let socket = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = Url::parse(&format!("http://{}", socket.local_addr().unwrap())).unwrap();
    let app = Router::new().fallback(answer).with_state(stub.clone());
    tokio::spawn(async move { axum::serve(socket, app).await });
    let sender = Arc::new(
        HttpCommands::new(url, OpsKeys::parse(&key_file()).unwrap(), Arc::new(Fixed)).unwrap(),
    );
    let harness = Harness::with_game(Arc::new(NoLiveFeed), sender.clone()).await;
    (harness, stub, sender)
}

async fn activate(root: &PgPool) {
    sqlx::raw_sql("INSERT INTO service_recovery_control SELECT true,'active',oid::bigint,'public'::regnamespace::oid::bigint,gen_random_uuid(),0 FROM pg_database WHERE datname=current_database()")
        .execute(root)
        .await
        .unwrap();
}

async fn account(root: &PgPool, nickname: Option<&str>) -> Uuid {
    let id = Uuid::new_v4();
    sqlx::query("INSERT INTO auth_accounts(id,nickname,created_at,last_seen_at) VALUES($1,$2,'2026-09-03T00:00:00Z','2026-12-20T00:00:00Z')")
        .bind(id)
        .bind(nickname)
        .execute(root)
        .await
        .unwrap();
    id
}

/// Times are seconds relative to the console's clock; `None` ends never.
#[allow(clippy::too_many_arguments)]
async fn sanction(
    root: &PgPool,
    account: Uuid,
    kind: &str,
    starts: i64,
    ends: Option<i64>,
    lifted: Option<i64>,
    issued_by: Uuid,
) -> Uuid {
    sqlx::query_scalar("INSERT INTO account_sanctions(account_id,kind,reason_code,starts_at,ends_at,issued_by_operator,issued_at,command_key,lifted_at,lifted_by_operator,lift_reason_code)
        VALUES($1,$2,'abusive_play',to_timestamp($3),to_timestamp($4),$5,to_timestamp($3),gen_random_uuid(),to_timestamp($6),CASE WHEN $6 IS NULL THEN NULL ELSE $5 END,CASE WHEN $6 IS NULL THEN NULL ELSE 'early_release' END) RETURNING id")
        .bind(account)
        .bind(kind)
        .bind((START + starts) as f64)
        .bind(ends.map(|ends| (START + ends) as f64))
        .bind(issued_by)
        .bind(lifted.map(|lifted| (START + lifted) as f64))
        .fetch_one(root)
        .await
        .unwrap()
}

/// Every command row of the audit log, oldest first.
async fn commands(
    harness: &Harness,
) -> Vec<(
    String,
    String,
    Option<String>,
    Option<String>,
    Option<Uuid>,
    Value,
)> {
    sqlx::query_as("SELECT action,outcome,reason_code,target_ref,command_key,detail FROM ops_admin.operator_audit_events WHERE command_key IS NOT NULL ORDER BY id")
        .fetch_all(&harness.root)
        .await
        .unwrap()
}

fn suspend(account: Uuid, duration: &str) -> Value {
    json!({"kind": "account_suspend", "account_id": account, "duration": duration,
           "reason": "abusive_play"})
}

async fn send(harness: &Harness, browser: &mut Browser, body: Value) -> Reply {
    harness.clock.advance(1);
    browser.post("/api/commands", body).await
}

fn submission(command: Value) -> Value {
    json!({"command_key": Uuid::new_v4(), "command": command})
}

#[tokio::test]
#[ignore = "requires real PostgreSQL; executed in database CI"]
async fn a_moderator_command_reaches_the_game_server_signed_and_audited_on_both_sides() {
    let (harness, stub, _) = harness().await;
    activate(&harness.root).await;
    let mut owner = harness.owner().await;
    let mut viewer = harness.member(&mut owner, "viewer").await;
    let mut moderator = harness.member(&mut owner, "moderator").await;
    let moderator_id: Uuid =
        sqlx::query_scalar("SELECT id FROM ops_admin.operators WHERE role='moderator'")
            .fetch_one(&harness.root)
            .await
            .unwrap();
    let player = account(&harness.root, Some("밤하늘지뢰")).await;

    send(&harness, &mut viewer, submission(suspend(player, "7d")))
        .await
        .error(403, "forbidden");
    let key = Uuid::new_v4();
    let body = json!({"command_key": key, "command": suspend(player, "7d"),
                      "memo": "  신고 R-2291 확인  "});
    let reply = send(&harness, &mut moderator, body.clone()).await;
    assert_eq!(reply.status, 200, "{:?}", reply.body);
    assert_eq!(reply.body["result"], "applied");
    let applied = reply.body["result_ref"].clone();
    assert!(applied.is_string());
    // The memo never leaves the operator service; the game server gets codes only.
    let received = stub.received.lock().unwrap().clone();
    assert_eq!(received.len(), 1);
    assert_eq!(
        received[0],
        json!({"command_key": key, "actor": {"operator_id": moderator_id, "role": "moderator"},
               "command": suspend(player, "7d")})
    );
    // The same key again is the same command, answered with the first result.
    let again = send(&harness, &mut moderator, body).await;
    assert_eq!(again.body, reply.body);
    let rows = commands(&harness).await;
    let player_ref = Some(player.to_string());
    assert_eq!(
        rows[..2],
        [
            (
                "sanction.suspend".into(),
                "requested".into(),
                Some("abusive_play".into()),
                player_ref.clone(),
                Some(key),
                json!({"duration": "7d", "memo": "신고 R-2291 확인"})
            ),
            (
                "sanction.suspend".into(),
                "succeeded".into(),
                None,
                player_ref,
                Some(key),
                json!({"result": "applied", "result_ref": applied})
            ),
        ]
    );
    assert_eq!(rows.len(), 4);

    // Refused before anything is written or sent.
    let refusals = [
        (submission(suspend(player, "permanent")), 403, "forbidden"),
        (
            json!({"command_key": Uuid::new_v4(), "command": suspend(player, "1d"), "memo": "가".repeat(201)}),
            400,
            "invalid",
        ),
        (
            json!({"command_key": Uuid::new_v4(), "command": suspend(player, "1d"), "confirmation": "밤하늘지뢰"}),
            400,
            "invalid",
        ),
        (
            json!({"command_key": Uuid::new_v4(), "command": {"kind": "account_suspend", "account_id": player, "duration": "7d", "reason": "abusive_play", "note": "x"}}),
            400,
            "invalid",
        ),
        (
            submission(
                json!({"kind": "account_suspend", "account_id": player, "duration": "2d", "reason": "abusive_play"}),
            ),
            400,
            "invalid",
        ),
    ];
    for (body, status, code) in refusals {
        send(&harness, &mut moderator, body)
            .await
            .error(status, code);
    }
    assert_eq!(stub.received.lock().unwrap().len(), 2);
    assert_eq!(commands(&harness).await.len(), 4);
    let denied: Vec<_> = harness
        .audit()
        .await
        .into_iter()
        .filter(|row| row.1 == "denied")
        .map(|row| row.2.unwrap())
        .collect();
    assert_eq!(denied, ["role_required", "role_required"]);

    // Lifting reads the measure first: one without an end is the owner's to lift.
    let timed = sanction(
        &harness.root,
        player,
        "play_suspension",
        -60,
        Some(86_400),
        None,
        moderator_id,
    )
    .await;
    let endless = sanction(
        &harness.root,
        player,
        "ranking_exclusion",
        -60,
        None,
        None,
        moderator_id,
    )
    .await;
    let lift = |id: Uuid| {
        submission(json!({"kind": "sanction_lift", "sanction_id": id, "reason": "appeal_accepted"}))
    };
    send(&harness, &mut moderator, lift(endless))
        .await
        .error(403, "forbidden");
    send(&harness, &mut moderator, lift(Uuid::new_v4()))
        .await
        .error(404, "not_found");
    assert_eq!(
        send(&harness, &mut moderator, lift(timed)).await.body["result"],
        "applied"
    );
    let completion = Uuid::new_v4();
    let reply = send(
        &harness,
        &mut moderator,
        submission(
            json!({"kind": "daily_invalidate", "completion_id": completion,
                          "reason": "cheating_suspected"}),
        ),
    )
    .await;
    assert_eq!(reply.body["result"], "applied");
    let reply = send(
        &harness,
        &mut moderator,
        submission(json!({"kind": "account_reset_nickname", "account_id": GONE,
                          "reason": "offensive_nickname"})),
    )
    .await;
    assert_eq!(
        reply.body,
        json!({"result": "not_found", "result_ref": null})
    );
    let rows = commands(&harness).await;
    let targets: Vec<_> = rows
        .iter()
        .filter(|row| row.1 == "requested")
        .map(|row| (row.0.as_str(), row.3.clone().unwrap()))
        .collect();
    assert_eq!(
        targets[2..],
        [
            ("sanction.lift", timed.to_string()),
            ("daily.invalidate", completion.to_string()),
            ("sanction.nickname_reset", GONE.to_string()),
        ]
    );
    assert_eq!(rows.last().unwrap().5, json!({"result": "not_found"}));
    harness.close().await;
}

#[tokio::test]
#[ignore = "requires real PostgreSQL; executed in database CI"]
async fn a_measure_without_an_end_needs_the_owner_a_fresh_passkey_and_the_retyped_target() {
    let (harness, stub, _) = harness().await;
    activate(&harness.root).await;
    let mut owner = harness.owner().await;
    let named = account(&harness.root, Some("밤하늘Jiroe")).await;
    let unnamed = account(&harness.root, None).await;
    let tail = &unnamed.to_string()[30..];
    let permanent = |account: Uuid, confirmation: Option<&str>| {
        json!({"command_key": Uuid::new_v4(), "confirmation": confirmation,
               "command": {"kind": "account_exclude_ranking", "account_id": account,
                           "duration": "permanent", "reason": "cheating_suspected"}})
    };
    harness.clock.advance(400);
    send(&harness, &mut owner, permanent(named, Some("밤하늘Jiroe")))
        .await
        .error(428, "reauth_required");
    owner.reauthenticate().await;
    for typed in [None, Some("밤하늘"), Some(tail)] {
        send(&harness, &mut owner, permanent(named, typed))
            .await
            .error(400, "confirmation_mismatch");
    }
    send(&harness, &mut owner, permanent(Uuid::new_v4(), Some("x")))
        .await
        .error(404, "not_found");
    assert!(stub.received.lock().unwrap().is_empty());
    // Nothing was sent, so the refusal carries no key: sending that key later with the right
    // name is one command whose answer the startup check can still settle.
    assert!(commands(&harness).await.is_empty());
    let mismatches: Vec<(String, Option<String>)> = sqlx::query_as(
        "SELECT action,target_ref FROM ops_admin.operator_audit_events WHERE outcome='denied' AND reason_code='confirmation_mismatch'",
    )
    .fetch_all(&harness.root)
    .await
    .unwrap();
    assert_eq!(mismatches.len(), 3);
    assert!(
        mismatches
            .iter()
            .all(|row| row.0 == "sanction.exclude_ranking" && row.1 == Some(named.to_string()))
    );
    for (account, typed) in [(named, " 밤하늘jiroe "), (unnamed, &tail.to_uppercase())] {
        let reply = send(&harness, &mut owner, permanent(account, Some(typed))).await;
        assert_eq!(reply.body["result"], "applied", "{typed}");
    }
    // Lifting a measure without an end is checked against the same fresh passkey.
    let owner_id: Uuid = sqlx::query_scalar("SELECT id FROM ops_admin.operators")
        .fetch_one(&harness.root)
        .await
        .unwrap();
    let endless = sanction(
        &harness.root,
        named,
        "play_suspension",
        -60,
        None,
        None,
        owner_id,
    )
    .await;
    let lift = json!({"command_key": Uuid::new_v4(), "command": {"kind": "sanction_lift",
                      "sanction_id": endless, "reason": "issued_in_error"}});
    harness.clock.advance(300);
    send(&harness, &mut owner, lift.clone())
        .await
        .error(428, "reauth_required");
    owner.reauthenticate().await;
    assert_eq!(
        send(&harness, &mut owner, lift).await.body["result"],
        "applied"
    );
    assert_eq!(stub.received.lock().unwrap().len(), 3);
    harness.close().await;
}

#[tokio::test]
#[ignore = "requires real PostgreSQL; executed in database CI"]
async fn a_match_void_needs_the_owner_a_fresh_passkey_and_the_last_six_of_the_match_id() {
    let (harness, stub, _) = harness().await;
    activate(&harness.root).await;
    let mut owner = harness.owner().await;
    let mut moderator = harness.member(&mut owner, "moderator").await;
    let game = Uuid::parse_str("9c2e71a0-3f5d-4e8b-a1c6-d02f8e4b7d93").unwrap();
    let void = |confirmation: Option<&str>| {
        json!({"command_key": Uuid::new_v4(), "confirmation": confirmation,
               "command": {"kind": "match_void", "match_id": game, "reason": "stuck_match"}})
    };
    send(&harness, &mut moderator, void(Some("4b7d93")))
        .await
        .error(403, "forbidden");
    harness.clock.advance(400);
    send(&harness, &mut owner, void(Some("4b7d93")))
        .await
        .error(428, "reauth_required");
    owner.reauthenticate().await;
    // The tail of a different match, part of it, or nothing at all is never sent.
    for typed in [None, Some("4b7d9"), Some("e4b7d93"), Some("2f8e4b")] {
        send(&harness, &mut owner, void(typed))
            .await
            .error(400, "confirmation_mismatch");
    }
    assert!(stub.received.lock().unwrap().is_empty());
    let mismatches: Vec<(String, Option<String>)> = sqlx::query_as(
        "SELECT action,target_ref FROM ops_admin.operator_audit_events WHERE outcome='denied' AND reason_code='confirmation_mismatch'",
    )
    .fetch_all(&harness.root)
    .await
    .unwrap();
    assert_eq!(
        mismatches,
        vec![("match.void".to_owned(), Some(game.to_string())); 4]
    );
    let reply = send(&harness, &mut owner, void(Some(" 4B7D93 "))).await;
    assert_eq!(reply.body["result"], "applied", "{:?}", reply.body);
    let received = stub.received.lock().unwrap().clone();
    assert_eq!(received.len(), 1);
    assert_eq!(
        received[0]["command"],
        json!({"kind": "match_void", "match_id": game, "reason": "stuck_match"})
    );
    // Room measures and report decisions name their target in the dialog and retype nothing.
    let room = Uuid::new_v4();
    for command in [
        json!({"kind": "room_close", "room_id": room, "reason": "offensive_room_name"}),
        json!({"kind": "room_reset_name", "room_id": room, "reason": "offensive_room_name"}),
        json!({"kind": "report_resolve", "report_id": Uuid::new_v4(),
               "resolution": {"outcome": "dismissed", "reason": "no_violation"}}),
    ] {
        let typed = json!({"command_key": Uuid::new_v4(), "command": command,
                           "confirmation": "4b7d93"});
        send(&harness, &mut moderator, typed)
            .await
            .error(400, "invalid");
        let reply = send(&harness, &mut moderator, submission(command)).await;
        assert_eq!(reply.body["result"], "applied", "{:?}", reply.body);
    }
    assert_eq!(stub.received.lock().unwrap().len(), 4);
    harness.close().await;
}

#[tokio::test]
#[ignore = "requires real PostgreSQL; executed in database CI"]
async fn game_server_answers_become_console_answers_and_unknown_ones_are_settled_later() {
    let (harness, stub, sender) = harness().await;
    activate(&harness.root).await;
    let mut owner = harness.owner().await;
    let mut moderator = harness.member(&mut owner, "moderator").await;
    let player = account(&harness.root, Some("쿼카")).await;
    let set = |mode| *stub.mode.lock().unwrap() = mode;
    for (mode, status, code, outcome, reason) in [
        (
            Mode::Forbidden,
            403,
            "forbidden",
            Some("denied"),
            Some("role_required"),
        ),
        (
            Mode::Reused,
            409,
            "conflict",
            Some("failed"),
            Some("command_key_reused"),
        ),
        (
            Mode::Disabled,
            503,
            "unavailable",
            Some("failed"),
            Some("commands_unavailable"),
        ),
        (Mode::Down, 503, "live_unavailable", None, None),
        (Mode::Garbage, 503, "live_unavailable", None, None),
    ] {
        set(mode);
        send(&harness, &mut moderator, submission(suspend(player, "1d")))
            .await
            .error(status, code);
        let rows = commands(&harness).await;
        let last = rows.last().unwrap();
        match outcome {
            Some(outcome) => {
                assert_eq!(
                    (last.1.as_str(), last.2.as_deref()),
                    (outcome, reason),
                    "{mode:?}"
                );
            }
            None => assert_eq!(last.1, "requested", "{mode:?}"),
        }
    }
    // The answer is lost after the command was applied; another never arrived at all.
    set(Mode::Lost);
    let applied = Uuid::new_v4();
    send(
        &harness,
        &mut moderator,
        json!({"command_key": applied, "command": suspend(player, "3d")}),
    )
    .await
    .error(503, "live_unavailable");
    let unsettled_before = commands(&harness)
        .await
        .iter()
        .filter(|row| row.1 == "requested")
        .count();
    assert_eq!(unsettled_before, 6);
    set(Mode::Answer);
    // Rows younger than a minute may still be on their way.
    let settled = settle_unconfirmed(&*harness.store, &*sender, harness.clock.now())
        .await
        .unwrap();
    assert_eq!(settled, 0);
    harness.clock.advance(61);
    let settled = settle_unconfirmed(&*harness.store, &*sender, harness.clock.now())
        .await
        .unwrap();
    assert_eq!(settled, 3);
    let rows = commands(&harness).await;
    let applied_rows: Vec<_> = rows.iter().filter(|row| row.4 == Some(applied)).collect();
    assert_eq!(applied_rows.len(), 2);
    assert_eq!(applied_rows[1].1, "succeeded");
    assert_eq!(applied_rows[1].5["result"], "applied");
    let not_received = rows
        .iter()
        .filter(|row| row.2.as_deref() == Some("not_received"))
        .count();
    assert_eq!(not_received, 2);
    // Settled once: a second start finds nothing left.
    let settled = settle_unconfirmed(&*harness.store, &*sender, harness.clock.now())
        .await
        .unwrap();
    assert_eq!(settled, 0);
    harness.close().await;
}

#[tokio::test]
#[ignore = "requires real PostgreSQL; executed in database CI"]
async fn nothing_is_sent_while_player_data_is_closed_or_the_request_cannot_be_recorded() {
    let (harness, stub, _) = harness().await;
    let mut owner = harness.owner().await;
    let mut moderator = harness.member(&mut owner, "moderator").await;
    let player = account(&harness.root, Some("쿼카")).await;
    // No active recovery row: the database counts as quarantined.
    send(&harness, &mut moderator, submission(suspend(player, "1d")))
        .await
        .error(423, "quarantined");
    activate(&harness.root).await;
    sqlx::raw_sql("ALTER TABLE ops_admin.operator_audit_events ADD CHECK (action <> 'sanction.suspend') NOT VALID")
        .execute(&harness.root)
        .await
        .unwrap();
    send(&harness, &mut moderator, submission(suspend(player, "1d")))
        .await
        .error(503, "unavailable");
    assert!(stub.received.lock().unwrap().is_empty());
    harness.close().await;
}

#[tokio::test]
#[ignore = "requires real PostgreSQL; executed in database CI"]
async fn the_player_page_shows_a_year_of_measures_and_which_daily_records_are_out() {
    let (harness, _, _) = harness().await;
    activate(&harness.root).await;
    let mut owner = harness.owner().await;
    let operator: Uuid = sqlx::query_scalar("SELECT id FROM ops_admin.operators")
        .fetch_one(&harness.root)
        .await
        .unwrap();
    let player = account(&harness.root, Some("밤하늘지뢰")).await;
    const DAY: i64 = 86_400;
    let active = sanction(
        &harness.root,
        player,
        "play_suspension",
        -DAY,
        Some(6 * DAY),
        None,
        operator,
    )
    .await;
    let ended = sanction(
        &harness.root,
        player,
        "ranking_exclusion",
        -9 * DAY,
        Some(-2 * DAY),
        None,
        operator,
    )
    .await;
    let lifted = sanction(
        &harness.root,
        player,
        "play_suspension",
        -5 * DAY,
        None,
        Some(-3 * DAY),
        operator,
    )
    .await;
    let reset = sanction(
        &harness.root,
        player,
        "nickname_reset",
        -4 * DAY,
        Some(-4 * DAY),
        None,
        Uuid::new_v4(),
    )
    .await;
    // Ended more than a year ago: kept for nobody to see, until cleanup removes it.
    sanction(
        &harness.root,
        player,
        "ranking_exclusion",
        -800 * DAY,
        Some(-790 * DAY),
        None,
        operator,
    )
    .await;
    let mut dailies = Vec::new();
    for days_ago in [0, 1] {
        let id: String = sqlx::query_scalar("INSERT INTO daily_definitions SELECT to_char(d,'YYYY-MM-DD')||':v1:'||repeat('b',64),d,1,'{}',d::timestamp AT TIME ZONE 'UTC',(d::timestamp AT TIME ZONE 'UTC')+interval '604800 seconds' FROM (SELECT (now() AT TIME ZONE 'UTC')::date-$1 AS d) x RETURNING id")
            .bind(days_ago)
            .fetch_one(&harness.root)
            .await
            .unwrap();
        dailies.push(id);
    }
    let daily = dailies[0].clone();
    let rival = account(&harness.root, Some("쿼카")).await;
    let mut completions = Vec::new();
    for (who, day, elapsed) in [
        (player, &dailies[0], 61_000_i64),
        (rival, &dailies[0], 72_000),
        (player, &dailies[1], 80_000),
    ] {
        let id: Uuid = sqlx::query_scalar("INSERT INTO daily_completions(id,account_id,daily_id,attempt_id,replay_digest,opened_safe,mistakes,replayed_elapsed_ms,completed_at,replay_json,replay_expires_at,record_expires_at,verified_elapsed_ms) SELECT gen_random_uuid(),$1,$2,gen_random_uuid(),decode(repeat('aa',32),'hex'),200,0,5000,t,'{}',t+interval '604800 seconds',t+interval '7776000 seconds',$3 FROM (SELECT date_trunc('second',now()) AS t) x RETURNING id")
            .bind(who)
            .bind(day)
            .bind(elapsed)
            .fetch_one(&harness.root)
            .await
            .unwrap();
        completions.push(id);
    }
    sqlx::query("INSERT INTO daily_completion_invalidations(completion_id,reason_code,invalidated_at,invalidated_by_operator,command_key) VALUES($1,'cheating_suspected',now(),$2,gen_random_uuid())")
        .bind(completions[0])
        .bind(operator)
        .execute(&harness.root)
        .await
        .unwrap();
    harness.clock.advance(1);
    let detail = owner.get(&format!("/api/accounts/{player}")).await.ok();
    assert_eq!(detail["daily_records"], 2);
    assert_eq!(detail["daily_invalidated"], 1);
    let sanctions = detail["sanctions"].as_array().unwrap();
    let summary: Vec<_> = sanctions
        .iter()
        .map(|s| {
            (
                s["id"].as_str().unwrap().to_owned(),
                s["state"].as_str().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        summary,
        [
            (active.to_string(), "active"),
            (reset.to_string(), "applied"),
            (lifted.to_string(), "lifted"),
            (ended.to_string(), "ended"),
        ]
    );
    assert_eq!(
        sanctions[0],
        json!({"id": active, "kind": "play_suspension", "reason": "abusive_play", "state": "active",
               "starts_at": START - DAY, "ends_at": START + 6 * DAY, "lifted_at": null,
               "lift_reason": null, "issued_by": "첫 관리자", "lifted_by": null})
    );
    assert_eq!(sanctions[2]["lift_reason"], "early_release");
    assert_eq!(sanctions[2]["lifted_by"], "첫 관리자");
    // An operator who no longer exists is shown as nobody, not as an ID.
    assert_eq!(sanctions[1]["issued_by"], Value::Null);
    harness.clock.advance(1);
    let records = owner
        .get(&format!("/api/dailies/{daily}/records"))
        .await
        .ok();
    let flags: Vec<_> = records
        .as_array()
        .unwrap()
        .iter()
        .map(|r| {
            (
                r["completion_id"].as_str().unwrap().to_owned(),
                r["invalidated"].clone(),
            )
        })
        .collect();
    assert_eq!(
        flags,
        [
            (completions[0].to_string(), json!(true)),
            (completions[1].to_string(), json!(false)),
        ]
    );
    harness.close().await;
}

fn notice(id: Uuid, texts: Value) -> Value {
    json!({"kind": "notice_publish", "notice_id": id, "notice_kind": "info", "starts_at": null,
           "ends_at": START + 3_600, "texts": texts, "reason": "service_announcement"})
}

#[tokio::test]
#[ignore = "requires real PostgreSQL; executed in database CI"]
async fn notices_need_a_moderator_and_maintenance_and_switches_an_owner_with_a_fresh_passkey() {
    let (harness, stub, _) = harness().await;
    // No recovery row: player data is closed, but service commands still go out.
    let mut owner = harness.owner().await;
    let mut moderator = harness.member(&mut owner, "moderator").await;
    let mut viewer = harness.member(&mut owner, "viewer").await;
    let id = Uuid::new_v4();
    let english = json!([{"locale": "en", "title": " Heads up ", "body": "Rooms open later."}]);
    let key = Uuid::new_v4();
    let reply = send(
        &harness,
        &mut moderator,
        json!({"command_key": key, "command": notice(id, english.clone()), "memo": "ticket 12"}),
    )
    .await;
    assert_eq!(reply.body["result"], "applied");
    // The game server gets the texts as they are stored.
    assert_eq!(
        stub.received.lock().unwrap()[0]["command"]["texts"][0]["title"],
        "Heads up"
    );
    let rows = commands(&harness).await;
    assert_eq!(rows.len(), 2);
    assert_eq!(
        (
            &rows[0].0,
            &rows[0].1,
            rows[0].2.as_deref(),
            rows[0].3.as_deref(),
            rows[0].4
        ),
        (
            &"notice.publish".to_owned(),
            &"requested".to_owned(),
            Some("service_announcement"),
            Some(id.to_string().as_str()),
            Some(key)
        )
    );
    assert_eq!(
        rows[0].5,
        json!({"notice_kind": "info", "ends_at": (START + 3_600).to_string(), "locales": "en",
               "memo": "ticket 12"})
    );
    assert_eq!(
        (&rows[1].0, &rows[1].1),
        (&"notice.publish".to_owned(), &"succeeded".to_owned())
    );
    send(
        &harness,
        &mut viewer,
        submission(notice(Uuid::new_v4(), english.clone())),
    )
    .await
    .error(403, "forbidden");
    let switch = json!({"kind": "switch_set", "key": "bot_backfill", "enabled": false,
                        "revision": 0, "reason": "incident_response"});
    send(&harness, &mut moderator, submission(switch.clone()))
        .await
        .error(403, "forbidden");
    harness.clock.advance(400);
    send(&harness, &mut owner, submission(switch.clone()))
        .await
        .error(428, "reauth_required");
    owner.reauthenticate().await;
    // Shapes the game server would refuse never leave: no English text, a window under five
    // minutes, and a retyped value no service command takes.
    let bad = [
        submission(notice(
            Uuid::new_v4(),
            json!([{"locale": "ko", "title": "안내", "body": "본문"}]),
        )),
        submission(
            json!({"kind": "maintenance_schedule", "window_id": Uuid::new_v4(),
                          "starts_at": START + 600, "ends_at": START + 840, "texts": english,
                          "reason": "planned_maintenance"}),
        ),
        json!({"command_key": Uuid::new_v4(), "command": switch, "confirmation": "bot_backfill"}),
    ];
    for body in bad {
        send(&harness, &mut owner, body).await.error(400, "invalid");
    }
    assert_eq!(stub.received.lock().unwrap().len(), 1);
    let key = Uuid::new_v4();
    let reply = send(
        &harness,
        &mut owner,
        json!({"command_key": key, "command": switch}),
    )
    .await;
    assert_eq!(reply.body["result"], "applied");
    let rows = commands(&harness).await;
    let asked = rows
        .iter()
        .find(|row| row.4 == Some(key) && row.1 == "requested")
        .unwrap();
    assert_eq!(
        (asked.0.as_str(), asked.3.as_deref(), &asked.5),
        (
            "switch.set",
            Some("bot_backfill"),
            &json!({"enabled": "false", "revision": "0"})
        )
    );
    assert_eq!(stub.received.lock().unwrap().len(), 2);
    harness.close().await;
}

#[tokio::test]
#[ignore = "requires real PostgreSQL; executed in database CI"]
async fn the_service_page_shows_notices_windows_and_switches_with_their_state_and_operator() {
    let (harness, _, _) = harness().await;
    let mut owner = harness.owner().await;
    let mut viewer = harness.member(&mut owner, "viewer").await;
    let (operator, name): (Uuid, String) =
        sqlx::query_as("SELECT id,display_name FROM ops_admin.operators WHERE role='owner'")
            .fetch_one(&harness.root)
            .await
            .unwrap();
    let insert = |kind: &'static str, starts: i64, ends: i64, withdrawn: Option<i64>| {
        let root = harness.root.clone();
        async move {
            let id = Uuid::new_v4();
            sqlx::query("INSERT INTO service_notices(id,kind,starts_at,ends_at,reason_code,created_by_operator,withdrawn_at,withdrawn_by_operator,withdraw_reason_code,command_key)
                VALUES($1,$2,now()+make_interval(secs=>$3),now()+make_interval(secs=>$4),'service_announcement',$5,now()+make_interval(secs=>$6),CASE WHEN $6 IS NULL THEN NULL ELSE $5 END,CASE WHEN $6 IS NULL THEN NULL ELSE 'issued_in_error' END,gen_random_uuid())")
                .bind(id)
                .bind(kind)
                .bind(starts as f64)
                .bind(ends as f64)
                .bind(operator)
                .bind(withdrawn.map(|at| at as f64))
                .execute(&root)
                .await
                .unwrap();
            sqlx::query("INSERT INTO service_notice_texts(notice_id,locale,title,body) VALUES($1,'ko','안내','본문'),($1,'en','Notice','Body')")
                .bind(id)
                .execute(&root)
                .await
                .unwrap();
            id
        }
    };
    const DAY: i64 = 86_400;
    let showing = insert("info", -60, 3_600, None).await;
    let ahead = insert("incident", 600, 7_200, None).await;
    let withdrawn = insert("info", -7_200, 3_600, Some(-60)).await;
    let ended = insert("info", -2 * DAY, -DAY, None).await;
    insert("info", -50 * DAY, -40 * DAY, None).await;
    let paused = insert("maintenance", -120, 600, None).await;
    let called_off = insert("maintenance", 900, 1_800, Some(-30)).await;
    for (notice, cancelled) in [(paused, false), (called_off, true)] {
        sqlx::query("INSERT INTO maintenance_windows(id,notice_id,starts_at,ends_at,reason_code,created_by_operator,cancelled_at,closed_by_operator,close_reason_code,command_key)
            SELECT $1,id,starts_at,ends_at,'planned_maintenance',$2,CASE WHEN $3 THEN withdrawn_at END,CASE WHEN $3 THEN $2 END,CASE WHEN $3 THEN 'issued_in_error' END,gen_random_uuid() FROM service_notices WHERE id=$1")
            .bind(notice)
            .bind(operator)
            .bind(cancelled)
            .execute(&harness.root)
            .await
            .unwrap();
    }
    sqlx::query("UPDATE service_switches SET enabled=false,revision=2,reason_code='abuse_mitigation',updated_by_operator=$1,updated_at=now()-interval '30 seconds' WHERE key='ads'")
        .bind(operator)
        .execute(&harness.root)
        .await
        .unwrap();
    // Not player data: it stays open while a recovery is checked.
    let page = viewer.get("/api/service").await.ok();
    let notices: Vec<(String, String, String)> = page["notices"]
        .as_array()
        .unwrap()
        .iter()
        .map(|notice| {
            (
                notice["id"].as_str().unwrap().to_owned(),
                notice["kind"].as_str().unwrap().to_owned(),
                notice["state"].as_str().unwrap().to_owned(),
            )
        })
        .collect();
    let expected = [
        (called_off, "maintenance", "withdrawn"),
        (ahead, "incident", "scheduled"),
        (showing, "info", "showing"),
        (paused, "maintenance", "showing"),
        (withdrawn, "info", "withdrawn"),
        (ended, "info", "ended"),
    ]
    .map(|(id, kind, state)| (id.to_string(), kind.to_owned(), state.to_owned()));
    assert_eq!(notices, expected);
    let first = &page["notices"][1];
    assert_eq!(first["created_by"], json!(name));
    assert_eq!(first["withdrawn_by"], Value::Null);
    assert_eq!(first["reason"], "service_announcement");
    // English first, then the order the game offers its languages in.
    assert_eq!(
        first["texts"],
        json!([{"locale": "en", "title": "Notice", "body": "Body"},
               {"locale": "ko", "title": "안내", "body": "본문"}])
    );
    assert_eq!(page["notices"][4]["withdrawn_by"], json!(name));
    let windows: Vec<(String, String)> = page["windows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|window| {
            (
                window["id"].as_str().unwrap().to_owned(),
                window["state"].as_str().unwrap().to_owned(),
            )
        })
        .collect();
    assert_eq!(
        windows,
        [
            (called_off.to_string(), "cancelled".to_owned()),
            (paused.to_string(), "active".to_owned())
        ]
    );
    assert_eq!(page["windows"][0]["closed_by"], json!(name));
    assert_eq!(page["windows"][0]["close_reason"], "issued_in_error");
    assert_eq!(page["windows"][1]["ended_early"], false);
    let switches = page["switches"].as_array().unwrap();
    let keys: Vec<_> = switches
        .iter()
        .map(|row| row["key"].as_str().unwrap())
        .collect();
    assert_eq!(
        keys,
        [
            "quick_match",
            "friend_rooms",
            "multiplayer_rooms",
            "bot_backfill",
            "daily_official",
            "player_reports",
            "ads"
        ]
    );
    assert_eq!(
        (
            &switches[6]["enabled"],
            &switches[6]["revision"],
            &switches[6]["reason"],
            &switches[6]["updated_by"]
        ),
        (
            &json!(false),
            &json!(2),
            &json!("abuse_mitigation"),
            &json!(name)
        )
    );
    assert!(switches[6]["updated_at"].is_i64());
    assert_eq!(
        (
            &switches[0]["enabled"],
            &switches[0]["updated_by"],
            &switches[0]["updated_at"]
        ),
        (&json!(true), &Value::Null, &Value::Null)
    );
    // The console's own clock, which moved while the operators signed in.
    assert!(page["now"].as_i64().unwrap() >= START);
    assert_eq!(page["live"]["state"], "unavailable");

    // The dashboard sums the same rows up: the window in force, the next one, and what is off.
    let later = insert("maintenance", 3 * DAY, 3 * DAY + 600, None).await;
    let soon = insert("maintenance", DAY, DAY + 600, None).await;
    for notice in [later, soon] {
        sqlx::query("INSERT INTO maintenance_windows(id,notice_id,starts_at,ends_at,reason_code,created_by_operator,command_key)
            SELECT $1,id,starts_at,ends_at,'planned_maintenance',$2,gen_random_uuid() FROM service_notices WHERE id=$1")
            .bind(notice)
            .bind(operator)
            .execute(&harness.root)
            .await
            .unwrap();
    }
    let service = viewer.get("/api/service").await.ok();
    let span = |id: Uuid| {
        let window = service["windows"]
            .as_array()
            .unwrap()
            .iter()
            .find(|window| window["id"] == json!(id))
            .unwrap();
        json!({"id": id, "starts_at": window["starts_at"], "ends_at": window["ends_at"]})
    };
    let dashboard = viewer.get("/api/dashboard").await.ok();
    assert_eq!(
        dashboard["service"],
        json!({"active_window": span(paused), "next_window": span(soon),
               "showing_notices": 2, "scheduled_notices": 3, "disabled_switches": ["ads"]})
    );
    harness
        .browser()
        .get("/api/service")
        .await
        .error(401, "unauthenticated");
    harness.close().await;
}
