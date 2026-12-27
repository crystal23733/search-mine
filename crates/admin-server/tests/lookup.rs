//! TS48: what operators may read about players, matches and totals, and nothing more.
mod support;
use serde_json::{Value, json};
use sqlx::PgPool;
use support::*;
use uuid::Uuid;

const DAY: i64 = 86_400;
const KEPT: i64 = 90 * DAY;
/// Planted wherever a secret lives, so any leak is found by searching for them.
const MARKERS: [&str; 4] = [
    "5ec2e75eed5ec2e7",
    "replay-marker",
    "d16e57d1",
    "70ce2070ce20",
];

async fn run(root: &PgPool, sql: &'static str) {
    sqlx::raw_sql(sql).execute(root).await.unwrap();
}

/// The state a deployment has while it serves players.
async fn activate(root: &PgPool) {
    run(root, "INSERT INTO service_recovery_control SELECT true,'active',oid::bigint,'public'::regnamespace::oid::bigint,gen_random_uuid(),0 FROM pg_database WHERE datname=current_database()").await;
}

async fn account(root: &PgPool, nickname: Option<&str>) -> Uuid {
    let id = Uuid::new_v4();
    sqlx::query("INSERT INTO auth_accounts(id,nickname,created_at,last_seen_at) VALUES($1,$2,'2026-09-03T15:59:59Z','2026-12-20T23:59:59Z')")
        .bind(id)
        .bind(nickname)
        .execute(root)
        .await
        .unwrap();
    sqlx::query("INSERT INTO auth_identities VALUES($1,$2,'google','https://accounts.google.com',decode('d16e57d1','hex')||decode(replace($2::text,'-',''),'hex')||decode(repeat('00',12),'hex'),1,now())")
        .bind(Uuid::new_v4())
        .bind(id)
        .execute(root)
        .await
        .unwrap();
    sqlx::query("INSERT INTO auth_sessions(id,account_id,token_hash,created_at,authenticated_at,expires_at) VALUES($1,$2,decode('70ce2070ce20','hex')||decode(replace($1::text,'-',''),'hex')||decode(repeat('00',10),'hex'),now(),now(),now()+interval '1 day')")
        .bind(Uuid::new_v4())
        .bind(id)
        .execute(root)
        .await
        .unwrap();
    id
}

struct Seat(Option<Uuid>, &'static str, Option<i16>);

/// Stores a finished match that ended `age` seconds ago.
async fn finish(root: &PgPool, room: bool, reason: &str, seats: &[Seat], age: i64) -> Uuid {
    let id = Uuid::new_v4();
    let count = seats.len() as i16;
    sqlx::query("INSERT INTO online_match_results(id,rules_hash,secret_seed,end_elapsed_ms,reason,recorded_at,seed_expires_at,retention_started_at,room_id,participant_count) VALUES($1,repeat('a',64),decode('5ec2e75eed5ec2e7','hex'),61000,$2,now()-$3*interval '1 second',now(),now()-$3*interval '1 second',$4,$5)")
        .bind(id)
        .bind(reason)
        .bind(age as f64)
        .bind(room.then(Uuid::new_v4))
        .bind(count)
        .execute(root)
        .await
        .unwrap();
    for (seat, Seat(account, outcome, rank)) in seats.iter().enumerate() {
        sqlx::query("INSERT INTO online_match_players(match_id,seat,account_id,is_bot,outcome,opened_safe,mistakes,accusations,correct_accusations,participant_count,rank) VALUES($1,$2,$3,$3 IS NULL,$4,120,1,2,1,$5,$6)")
            .bind(id)
            .bind(seat as i16)
            .bind(account)
            .bind(outcome)
            .bind(count)
            .bind(rank)
            .execute(root)
            .await
            .unwrap();
    }
    id
}

async fn daily(root: &PgPool, days_ago: i32) -> String {
    sqlx::query_scalar("INSERT INTO daily_definitions SELECT to_char(d,'YYYY-MM-DD')||':v1:'||repeat('b',64),d,1,'{}',d::timestamp AT TIME ZONE 'UTC',(d::timestamp AT TIME ZONE 'UTC')+interval '604800 seconds' FROM (SELECT (now() AT TIME ZONE 'UTC')::date-$1 AS d) x RETURNING id")
        .bind(days_ago)
        .fetch_one(root)
        .await
        .unwrap()
}

async fn complete(
    root: &PgPool,
    daily: &str,
    account: Uuid,
    elapsed: Option<i64>,
    mistakes: i32,
    age: i64,
) {
    sqlx::query("INSERT INTO daily_completions(id,account_id,daily_id,attempt_id,replay_digest,opened_safe,mistakes,replayed_elapsed_ms,completed_at,replay_json,replay_expires_at,record_expires_at,verified_elapsed_ms) SELECT gen_random_uuid(),$1,$2,gen_random_uuid(),decode(repeat('d16e57d1',8),'hex'),200,$3,5000,t,'{\"marker\":\"replay-marker\"}',t+interval '604800 seconds',t+interval '7776000 seconds',$4 FROM (SELECT date_trunc('second',now())-$5*interval '1 second' AS t) x")
        .bind(account)
        .bind(daily)
        .bind(mistakes)
        .bind(elapsed)
        .bind(age as f64)
        .execute(root)
        .await
        .unwrap();
}

fn keys(value: &Value) -> Vec<&str> {
    let mut keys: Vec<_> = value
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    keys.sort_unstable();
    keys
}
#[track_caller]
fn clean(value: &Value) {
    let text = value.to_string();
    for marker in MARKERS {
        assert!(!text.contains(marker), "{marker} in {text}");
    }
}
/// Each request leaves the per-second query window of the one before it.
async fn read(harness: &Harness, browser: &mut Browser, path: &str) -> Reply {
    harness.clock.advance(1);
    let reply = browser.get(path).await;
    clean(&reply.body);
    reply
}

#[tokio::test]
#[ignore = "requires real PostgreSQL; executed in database CI"]
async fn accounts_are_found_by_identifier_or_nickname_prefix_twenty_at_a_time() {
    let harness = Harness::new().await;
    activate(&harness.root).await;
    let mut viewer = harness.owner().await;
    for number in 0..45 {
        account(&harness.root, Some(&format!("Player{number:02}"))).await;
    }
    // The same name twice, and one that sorts right after the prefix range.
    let twins = [
        account(&harness.root, Some("player07")).await,
        account(&harness.root, Some("PLAYER07")).await,
    ];
    account(&harness.root, Some("Playes")).await;
    let korean = account(&harness.root, Some("밤하늘지뢰")).await;
    let unnamed = account(&harness.root, None).await;

    let mut found = Vec::new();
    let mut path = "/api/search?q=pLaYeR".to_string();
    let mut sizes = Vec::new();
    loop {
        let page = read(&harness, &mut viewer, &path).await.ok();
        let accounts = page["accounts"].as_array().unwrap();
        sizes.push(accounts.len());
        found.extend(
            accounts
                .iter()
                .map(|row| row["id"].as_str().unwrap().to_string()),
        );
        assert_eq!(page["match_id"], json!(null));
        let Some(next) = page["next"].as_str() else {
            break;
        };
        path = format!("/api/search?q=pLaYeR&after={next}");
    }
    assert_eq!(sizes, [20, 20, 7]);
    let mut distinct = found.clone();
    distinct.sort_unstable();
    distinct.dedup();
    assert_eq!(distinct.len(), 47, "no row is repeated or skipped");
    assert!(twins.iter().all(|id| found.contains(&id.to_string())));

    let page = read(&harness, &mut viewer, "/api/search?q=%EB%B0%A4%ED%95%98")
        .await
        .ok();
    assert_eq!(page["accounts"][0]["id"], json!(korean));
    assert_eq!(
        page["accounts"][0],
        json!({"id": korean, "nickname": "밤하늘지뢰", "created_on": "2026-09-03", "last_seen_on": "2026-12-20"}),
        "days only, and nothing else about the account"
    );
    let page = read(&harness, &mut viewer, &format!("/api/search?q={unnamed}"))
        .await
        .ok();
    assert_eq!(page["accounts"][0]["nickname"], json!(null));
    let page = read(
        &harness,
        &mut viewer,
        &format!("/api/search?q={}", Uuid::new_v4()),
    )
    .await
    .ok();
    assert_eq!(
        page,
        json!({"accounts": [], "match_id": null, "next": null})
    );

    for query in [
        "q=a",
        "q=%20a%20",
        "q=",
        "",
        "q=player&after=x",
        "q=player&limit=500",
        "q=%00%00",
    ] {
        read(&harness, &mut viewer, &format!("/api/search?{query}"))
            .await
            .error(400, "invalid");
    }
    // A percent sign is a character, not a wildcard.
    let page = read(&harness, &mut viewer, "/api/search?q=%25%25")
        .await
        .ok();
    assert_eq!(page["accounts"], json!([]));
    harness.close().await;
}

#[tokio::test]
#[ignore = "requires real PostgreSQL; executed in database CI"]
async fn an_account_shows_ninety_days_of_results_and_the_visit_is_recorded() {
    let harness = Harness::new().await;
    activate(&harness.root).await;
    let mut viewer = harness.owner().await;
    let operator: Uuid = sqlx::query_scalar("SELECT id FROM ops_admin.operators")
        .fetch_one(&harness.root)
        .await
        .unwrap();
    let player = account(&harness.root, Some("지뢰왕")).await;
    let other = account(&harness.root, Some("상대")).await;
    let expired = finish(
        &harness.root,
        false,
        "clear",
        &[
            Seat(Some(player), "win", None),
            Seat(Some(other), "loss", None),
        ],
        KEPT,
    )
    .await;
    let oldest = finish(
        &harness.root,
        false,
        "clear",
        &[Seat(Some(player), "win", None), Seat(None, "loss", None)],
        KEPT - 60,
    )
    .await;
    let room = finish(
        &harness.root,
        true,
        "timeout",
        &[
            Seat(Some(other), "win", Some(1)),
            Seat(Some(player), "loss", Some(2)),
        ],
        60,
    )
    .await;
    let today = daily(&harness.root, 0).await;
    let old = daily(&harness.root, 89).await;
    complete(&harness.root, &today, player, Some(9000), 0, 0).await;
    complete(&harness.root, &old, player, None, 0, KEPT + 1).await;

    let detail = read(&harness, &mut viewer, &format!("/api/accounts/{player}"))
        .await
        .ok();
    assert_eq!(
        keys(&detail),
        [
            "account",
            "daily_invalidated",
            "daily_records",
            "matches",
            "sanctions"
        ]
    );
    assert_eq!(detail["daily_records"], json!(1));
    let matches = detail["matches"].as_array().unwrap();
    let ids: Vec<_> = matches.iter().map(|row| row["match_id"].clone()).collect();
    assert_eq!(
        ids,
        [json!(room), json!(oldest)],
        "newest first, without {expired}"
    );
    assert_eq!(
        keys(&matches[0]),
        [
            "ended_at",
            "forfeited",
            "match_id",
            "mode",
            "opened_safe",
            "outcome",
            "participants",
            "rank",
            "reason",
            "tied",
            "with_bot"
        ]
    );
    assert_eq!(
        (
            &matches[0]["mode"],
            &matches[0]["rank"],
            &matches[0]["with_bot"]
        ),
        (&json!("room"), &json!(2), &json!(false))
    );
    assert_eq!(
        (
            &matches[1]["mode"],
            &matches[1]["rank"],
            &matches[1]["with_bot"]
        ),
        (&json!("duel"), &json!(null), &json!(true))
    );

    for _ in 0..25 {
        finish(
            &harness.root,
            false,
            "clear",
            &[Seat(Some(player), "win", None), Seat(None, "loss", None)],
            30,
        )
        .await;
    }
    let detail = read(&harness, &mut viewer, &format!("/api/accounts/{player}"))
        .await
        .ok();
    assert_eq!(detail["matches"].as_array().unwrap().len(), 20);

    // Looking is recorded with the identifier only; a missing account leaves nothing to record.
    read(
        &harness,
        &mut viewer,
        &format!("/api/accounts/{}", Uuid::new_v4()),
    )
    .await
    .error(404, "not_found");
    let rows: Vec<(Uuid, String, String, String, Value)> = sqlx::query_as("SELECT operator_id,target_kind,target_ref,outcome,detail FROM ops_admin.operator_audit_events WHERE action='account.viewed'")
        .fetch_all(&harness.root)
        .await
        .unwrap();
    let visit = (
        operator,
        "account".to_string(),
        player.to_string(),
        "succeeded".to_string(),
        json!({}),
    );
    assert_eq!(rows, [visit.clone(), visit]);

    // Deleting the account ends every way of finding it.
    sqlx::query("DELETE FROM auth_accounts WHERE id=$1")
        .bind(player)
        .execute(&harness.root)
        .await
        .unwrap();
    read(&harness, &mut viewer, &format!("/api/accounts/{player}"))
        .await
        .error(404, "not_found");
    let page = read(&harness, &mut viewer, &format!("/api/search?q={player}"))
        .await
        .ok();
    assert_eq!(page["accounts"], json!([]));
    harness.close().await;
}

#[tokio::test]
#[ignore = "requires real PostgreSQL; executed in database CI"]
async fn nothing_is_shown_when_the_visit_cannot_be_recorded() {
    let harness = Harness::new().await;
    activate(&harness.root).await;
    let mut viewer = harness.owner().await;
    let player = account(&harness.root, Some("지뢰왕")).await;
    run(&harness.root, "ALTER TABLE ops_admin.operator_audit_events ADD CHECK (action <> 'account.viewed') NOT VALID").await;
    let reply = read(&harness, &mut viewer, &format!("/api/accounts/{player}")).await;
    reply.error(503, "unavailable");
    assert_eq!(keys(&reply.body), ["error"]);
    harness.close().await;
}

#[tokio::test]
#[ignore = "requires real PostgreSQL; executed in database CI"]
async fn a_match_shows_every_seat_but_never_the_board() {
    let harness = Harness::new().await;
    activate(&harness.root).await;
    let mut viewer = harness.owner().await;
    let mut players = Vec::new();
    for name in ["하나", "둘둘", "셋셋", "넷넷"] {
        players.push(account(&harness.root, Some(name)).await);
    }
    let seats: Vec<_> = players
        .iter()
        .enumerate()
        .map(|(seat, id)| {
            Seat(
                Some(*id),
                if seat == 0 { "win" } else { "loss" },
                Some(seat as i16 + 1),
            )
        })
        .collect();
    let room = finish(&harness.root, true, "clear", &seats, 60).await;
    sqlx::query("DELETE FROM auth_accounts WHERE id=$1")
        .bind(players[2])
        .execute(&harness.root)
        .await
        .unwrap();
    sqlx::query("UPDATE auth_accounts SET nickname='새이름' WHERE id=$1")
        .bind(players[1])
        .execute(&harness.root)
        .await
        .unwrap();

    let found = read(&harness, &mut viewer, &format!("/api/search?q={room}"))
        .await
        .ok();
    assert_eq!(
        found,
        json!({"accounts": [], "match_id": room, "next": null})
    );
    let detail = read(&harness, &mut viewer, &format!("/api/matches/{room}"))
        .await
        .ok();
    assert_eq!(
        keys(&detail),
        [
            "duration_ms",
            "ended_at",
            "match_id",
            "mode",
            "participants",
            "players",
            "reason",
            "rules_hash"
        ]
    );
    assert_eq!(
        (&detail["participants"], &detail["duration_ms"]),
        (&json!(4), &json!(61000))
    );
    let rows = detail["players"].as_array().unwrap();
    let seen: Vec<_> = rows
        .iter()
        .map(|row| {
            (
                row["seat"].as_i64().unwrap(),
                row["kind"].as_str().unwrap(),
                row["nickname"].as_str(),
            )
        })
        .collect();
    assert_eq!(
        seen,
        [
            (0, "account", Some("하나")),
            (1, "account", Some("새이름")),
            (2, "deleted", None),
            (3, "account", Some("넷넷"))
        ]
    );
    assert_eq!(rows[2]["outcome"], json!(null));
    assert_eq!(
        keys(&rows[0]),
        [
            "account_id",
            "forfeited",
            "kind",
            "nickname",
            "opened_safe",
            "outcome",
            "rank",
            "seat",
            "tied"
        ]
    );

    let duel = finish(
        &harness.root,
        false,
        "forfeit",
        &[
            Seat(Some(players[0]), "win", None),
            Seat(None, "loss", None),
        ],
        60,
    )
    .await;
    let detail = read(&harness, &mut viewer, &format!("/api/matches/{duel}"))
        .await
        .ok();
    assert_eq!(
        (&detail["mode"], &detail["reason"]),
        (&json!("duel"), &json!("forfeit"))
    );
    assert_eq!(
        (
            &detail["players"][1]["kind"],
            &detail["players"][1]["account_id"]
        ),
        (&json!("bot"), &json!(null))
    );

    let expired = finish(
        &harness.root,
        false,
        "clear",
        &[
            Seat(Some(players[0]), "win", None),
            Seat(None, "loss", None),
        ],
        KEPT,
    )
    .await;
    read(&harness, &mut viewer, &format!("/api/matches/{expired}"))
        .await
        .error(404, "not_found");
    let recorded: Vec<String> = sqlx::query_scalar("SELECT target_ref FROM ops_admin.operator_audit_events WHERE action='match.viewed' AND target_kind='match' ORDER BY id")
        .fetch_all(&harness.root)
        .await
        .unwrap();
    assert_eq!(recorded, [room.to_string(), duel.to_string()]);
    harness.close().await;
}

#[tokio::test]
#[ignore = "requires real PostgreSQL; executed in database CI"]
async fn dailies_list_verified_times_in_the_public_order() {
    let harness = Harness::new().await;
    activate(&harness.root).await;
    let mut viewer = harness.owner().await;
    let today = daily(&harness.root, 0).await;
    let yesterday = daily(&harness.root, 1).await;
    let mut ids = Vec::new();
    for (name, elapsed, mistakes) in [
        (Some("느림"), Some(9000), 0),
        (Some("빠름"), Some(4000), 3),
        (Some("동률"), Some(4000), 1),
        (Some("시간없음"), None, 0),
        (None, Some(1000), 0),
    ] {
        let id = account(&harness.root, name).await;
        complete(&harness.root, &today, id, elapsed, mistakes, 0).await;
        ids.push(id);
    }
    let days = read(&harness, &mut viewer, "/api/dailies").await.ok();
    assert_eq!(days.as_array().unwrap().len(), 2);
    assert_eq!(
        (
            &days[0]["daily_id"],
            &days[0]["completions"],
            &days[0]["timed"]
        ),
        (&json!(today), &json!(5), &json!(4))
    );
    assert_eq!(
        (&days[1]["daily_id"], &days[1]["completions"]),
        (&json!(yesterday), &json!(0))
    );
    let rows = read(
        &harness,
        &mut viewer,
        &format!("/api/dailies/{today}/records"),
    )
    .await
    .ok();
    let names: Vec<_> = rows
        .as_array()
        .unwrap()
        .iter()
        .map(|row| row["nickname"].as_str().unwrap())
        .collect();
    assert_eq!(
        names,
        ["동률", "빠름", "느림"],
        "a name is required, as in the public ranking"
    );
    assert_eq!(
        keys(&rows[0]),
        [
            "account_id",
            "completed_at",
            "completion_id",
            "elapsed_ms",
            "invalidated",
            "mistakes",
            "nickname"
        ]
    );
    assert_eq!(rows[0]["account_id"], json!(ids[2]));
    assert_eq!(
        read(&harness, &mut viewer, "/api/dailies/unknown/records")
            .await
            .ok(),
        json!([])
    );
    read(
        &harness,
        &mut viewer,
        &format!("/api/dailies/{}/records", "x".repeat(129)),
    )
    .await
    .error(400, "invalid");
    harness.close().await;
}

#[tokio::test]
#[ignore = "requires real PostgreSQL; executed in database CI"]
async fn a_recovery_closes_player_data_but_not_the_dashboard() {
    let harness = Harness::new().await;
    let mut viewer = harness.owner().await;
    let player = account(&harness.root, Some("지뢰왕")).await;
    let game = finish(
        &harness.root,
        false,
        "clear",
        &[Seat(Some(player), "win", None), Seat(None, "loss", None)],
        60,
    )
    .await;
    finish(
        &harness.root,
        false,
        "server_failure",
        &[Seat(Some(player), "abort", None), Seat(None, "abort", None)],
        60,
    )
    .await;
    // An operator's void is stopped like a server failure.
    let voided = finish(
        &harness.root,
        false,
        "operator_void",
        &[Seat(Some(player), "abort", None), Seat(None, "abort", None)],
        60,
    )
    .await;
    // The game counts a match someone walked away from as played, and so does the dashboard.
    finish(
        &harness.root,
        false,
        "abandoned",
        &[Seat(Some(player), "loss", None), Seat(None, "win", None)],
        60,
    )
    .await;
    finish(
        &harness.root,
        false,
        "clear",
        &[Seat(Some(player), "win", None), Seat(None, "loss", None)],
        DAY + 60,
    )
    .await;
    let today = daily(&harness.root, 0).await;
    complete(&harness.root, &today, player, Some(9000), 0, 0).await;
    let paths = [
        "/api/search?q=%EC%A7%80%EB%A2%B0".to_string(),
        format!("/api/search?q={player}"),
        format!("/api/accounts/{player}"),
        format!("/api/matches/{game}"),
        "/api/dailies".into(),
        format!("/api/dailies/{today}/records"),
        "/api/reports/summary".into(),
    ];
    // A missing row is how a restored backup starts.
    for (state, change) in [
        ("quarantined", "DELETE FROM service_recovery_control"),
        (
            "quarantined",
            "INSERT INTO service_recovery_control SELECT true,'quarantined',oid::bigint,'public'::regnamespace::oid::bigint,gen_random_uuid(),0 FROM pg_database WHERE datname=current_database()",
        ),
        // Active, but copied from another database.
        (
            "quarantined",
            "UPDATE service_recovery_control SET state='active',database_oid=database_oid+1",
        ),
    ] {
        run(&harness.root, change).await;
        for path in &paths {
            read(&harness, &mut viewer, path)
                .await
                .error(423, "quarantined");
        }
        let dashboard = read(&harness, &mut viewer, "/api/dashboard").await.ok();
        // The service summary is about the service, so it stays; reports are about players.
        assert_eq!(
            (
                &dashboard["recovery"],
                &dashboard["activity"],
                &dashboard["reports"]
            ),
            (&json!(state), &json!(null), &json!(null))
        );
        assert_eq!(dashboard["service"]["disabled_switches"], json!([]));
        // The views refuse as well, whatever the service does.
        let mut tx = harness.root.begin().await.unwrap();
        sqlx::query("SET LOCAL ROLE liar_admin_read")
            .execute(&mut *tx)
            .await
            .unwrap();
        let rows: i64 = sqlx::query_scalar("SELECT (SELECT count(*) FROM ops_read.account_lookup)+(SELECT count(*) FROM ops_read.match_summary)+(SELECT count(*) FROM ops_read.match_participants)+(SELECT count(*) FROM ops_read.daily_records)+(SELECT count(*) FROM ops_read.daily_status)+(SELECT count(*) FROM ops_read.recent_activity)")
            .fetch_one(&mut *tx)
            .await
            .unwrap();
        assert_eq!(rows, 0);
    }
    run(&harness.root, "DELETE FROM service_recovery_control").await;
    activate(&harness.root).await;
    for path in &paths {
        read(&harness, &mut viewer, path).await.ok();
    }
    let dashboard = read(&harness, &mut viewer, "/api/dashboard").await.ok();
    assert_eq!(dashboard["recovery"], json!("active"));
    assert_eq!(dashboard["reports"]["open"], json!(0));
    assert_eq!(
        dashboard["activity"],
        json!({"completed_matches": 2, "stopped_matches": 2, "new_accounts": 0})
    );
    let detail = read(&harness, &mut viewer, &format!("/api/matches/{voided}"))
        .await
        .ok();
    assert_eq!(detail["reason"], json!("operator_void"));
    run(
        &harness.root,
        "UPDATE service_recovery_control SET state='sealed'",
    )
    .await;
    read(&harness, &mut viewer, &paths[0])
        .await
        .error(423, "quarantined");
    assert_eq!(
        read(&harness, &mut viewer, "/api/dashboard").await.ok()["recovery"],
        json!("sealed")
    );
    harness.close().await;
}

#[tokio::test]
#[ignore = "requires real PostgreSQL; executed in database CI"]
async fn the_dashboard_keeps_missing_incomplete_and_zero_apart() {
    let harness = Harness::new().await;
    activate(&harness.root).await;
    let mut viewer = harness.owner().await;
    let empty = read(&harness, &mut viewer, "/api/dashboard").await.ok();
    assert_eq!(
        keys(&empty),
        [
            "activity",
            "live",
            "now",
            "recovery",
            "reports",
            "returning",
            "service",
            "weekly"
        ]
    );
    // Nothing scheduled and every switch on is a summary of its own, not a missing one.
    assert_eq!(
        empty["service"],
        json!({"active_window": null, "next_window": null, "showing_notices": 0,
               "scheduled_notices": 0, "disabled_switches": []})
    );
    assert_eq!(
        empty["reports"],
        json!({"open": 0, "received_day": 0, "overdue": 0, "by_reason": [
            {"reason": "offensive_nickname", "open": 0},
            {"reason": "offensive_room_name", "open": 0},
            {"reason": "abusive_play", "open": 0},
            {"reason": "cheating_suspected", "open": 0},
        ], "resolved_month": 0, "resolution_p90": null})
    );
    // Without a listener configured the live part is never a row of zeros.
    assert_eq!(
        empty["live"],
        json!({"state": "unavailable", "observed_at": null, "snapshot": null})
    );
    assert_eq!(
        (&empty["weekly"], &empty["returning"]),
        (&json!([]), &json!(null))
    );
    assert_eq!(empty["activity"]["completed_matches"], json!(0));
    run(&harness.root, "INSERT INTO product_metric_aggregates(metric,period,computed_at,observed_through,expires_at,complete,participants,repeat_accounts,human_participations,bot_participations)
        SELECT 'weekly_nsm',DATE '2026-10-05'+7*w,1700000000,1700000000,253402300799,w<9,w,0,w,0 FROM generate_series(0,9) w;
        INSERT INTO product_metric_aggregates(metric,period,computed_at,observed_through,expires_at,complete,sample_size,retained) VALUES
        ('d7','2026-12-01',1700000000,1700000000,253402300799,true,86,27),('d7','2026-12-02',1700000000,1700000000,253402300799,false,90,NULL),
        ('d7','2026-12-03',1600000000,1600000000,1700000000,true,1,1)").await;
    let full = read(&harness, &mut viewer, "/api/dashboard").await.ok();
    let weekly = full["weekly"].as_array().unwrap();
    assert_eq!(weekly.len(), 8);
    assert_eq!(
        (
            &weekly[0]["week"],
            &weekly[0]["complete"],
            &weekly[0]["participants"]
        ),
        (&json!("2026-12-07"), &json!(false), &json!(9))
    );
    assert_eq!(
        full["returning"],
        json!({"cohort": "2026-12-02", "computed_at": 1_700_000_000, "complete": false, "sample_size": 90, "retained": null}),
        "an expired aggregate is gone and an unfinished one has no result"
    );
    harness.close().await;
}

#[tokio::test]
#[ignore = "requires real PostgreSQL; executed in database CI"]
async fn the_read_role_reaches_views_only_and_changes_nothing() {
    let harness = Harness::new().await;
    activate(&harness.root).await;
    let tables: Vec<(String, String)> = sqlx::query_as("SELECT table_schema::text,table_name::text FROM information_schema.tables WHERE table_type='BASE TABLE' AND table_schema IN ('public','ops_admin')")
        .fetch_all(&harness.root)
        .await
        .unwrap();
    assert!(tables.len() > 25);
    let mut statements: Vec<_> = tables
        .iter()
        .map(|(schema, table)| format!("SELECT 1 FROM {schema}.{table}"))
        .collect();
    statements.extend(
        [
            "CREATE TABLE ops_read.extra(id int)",
            "CREATE TABLE public.extra(id int)",
            "DELETE FROM ops_read.account_lookup",
            "UPDATE ops_read.metrics SET complete=true",
        ]
        .map(String::from),
    );
    for statement in statements {
        let mut tx = harness.root.begin().await.unwrap();
        sqlx::query("SET LOCAL ROLE liar_admin_read")
            .execute(&mut *tx)
            .await
            .unwrap();
        let error = sqlx::raw_sql(sqlx::AssertSqlSafe(statement.clone()))
            .execute(&mut *tx)
            .await
            .unwrap_err();
        let code = error
            .as_database_error()
            .and_then(|error| error.code().map(|code| code.to_string()));
        assert_eq!(code.as_deref(), Some("42501"), "{statement}");
    }
    for role in ["liar_app", "liar_admin_auth"] {
        let allowed: bool =
            sqlx::query_scalar("SELECT has_schema_privilege($1,'ops_read','USAGE')")
                .bind(role)
                .fetch_one(&harness.root)
                .await
                .unwrap();
        assert!(!allowed, "{role}");
    }
    // Every readable column is named here, so adding one is a deliberate decision.
    let columns: Vec<String> = sqlx::query_scalar("SELECT table_name||'.'||column_name FROM information_schema.columns WHERE table_schema='ops_read' AND (column_name ~ 'seed|digest|token|replay|hash|locale|consent|identity|provider|room_id|board|code') ORDER BY 1")
        .fetch_all(&harness.root)
        .await
        .unwrap();
    // Each name here was reviewed: the fixed reason words a player is shown about a measure,
    // a fixed command result word, a fixed job result word, a public rules version, the fixed
    // reason words of notices, maintenance windows and switches, and the fixed reason word a
    // reporter chose.
    assert_eq!(
        columns,
        [
            "account_sanctions.lift_reason_code",
            "account_sanctions.reason_code",
            "command_receipts.result_code",
            "job_runs.result_code",
            "maintenance_windows.close_reason_code",
            "maintenance_windows.reason_code",
            "match_summary.rules_hash",
            "player_reports.reason_code",
            "service_notices.reason_code",
            "service_switches.reason_code"
        ]
    );
    harness.close().await;
}

#[tokio::test]
#[ignore = "requires real PostgreSQL; executed in database CI"]
async fn the_daily_new_account_count_uses_an_index_instead_of_reading_every_account() {
    let harness = Harness::new().await;
    activate(&harness.root).await;
    let mut tx = harness.root.begin().await.unwrap();
    // A small test table is cheaper to read whole, so the planner is told not to, to see
    // whether an index can answer at all.
    sqlx::query("SET LOCAL enable_seqscan = off")
        .execute(&mut *tx)
        .await
        .unwrap();
    let plan: Vec<String> =
        sqlx::query_scalar("EXPLAIN SELECT new_accounts FROM ops_read.recent_activity")
            .fetch_all(&mut *tx)
            .await
            .unwrap();
    let plan = plan.join("\n");
    assert!(plan.contains("auth_accounts_created_at"), "{plan}");
    assert!(!plan.contains("Seq Scan on auth_accounts"), "{plan}");
    tx.rollback().await.unwrap();
    harness.close().await;
}
