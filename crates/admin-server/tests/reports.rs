//! TS51: the report queue as operators read it. The reporter is never part of it.
mod support;
use liar_admin_server::ports::Clock;
use serde_json::{Value, json};
use sqlx::PgPool;
use support::*;
use uuid::Uuid;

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

struct Report {
    reporter: Uuid,
    target: Uuid,
    room: bool,
    reason: &'static str,
    text: Option<&'static str>,
    /// Hours before now.
    age: i64,
}

async fn report(root: &PgPool, report: Report) -> (Uuid, Uuid) {
    let (id, context) = (Uuid::new_v4(), Uuid::new_v4());
    sqlx::query("INSERT INTO player_reports(id,reporter_account_id,target_account_id,context_kind,context_id,reason_code,reported_text,created_at) VALUES($1,$2,$3,$4,$5,$6,$7,now()-$8*interval '1 hour')")
        .bind(id)
        .bind(report.reporter)
        .bind(report.target)
        .bind(if report.room { "room" } else { "match" })
        .bind(context)
        .bind(report.reason)
        .bind(report.text)
        .bind(report.age as f64)
        .execute(root)
        .await
        .unwrap();
    (id, context)
}

/// One read a second, under the console's own rate limit.
async fn read(harness: &Harness, browser: &mut Browser, path: &str) -> Reply {
    harness.clock.advance(1);
    browser.get(path).await
}

fn ids(body: &Value) -> Vec<String> {
    body["reports"]
        .as_array()
        .unwrap_or_else(|| panic!("{body}"))
        .iter()
        .map(|row| row["id"].as_str().unwrap().to_owned())
        .collect()
}

#[tokio::test]
#[ignore = "requires real PostgreSQL; executed in database CI"]
async fn the_queue_puts_the_oldest_open_report_first_and_never_names_the_reporter() {
    let harness = Harness::new().await;
    let root = &harness.root;
    activate(root).await;
    let mut owner = harness.owner().await;
    let mut viewer = harness.member(&mut owner, "viewer").await;
    let owner_id: Uuid = sqlx::query_scalar("SELECT id FROM ops_admin.operators")
        .fetch_one(root)
        .await
        .unwrap();
    let (first, second) = (
        account(root, Some("고발자")).await,
        account(root, None).await,
    );
    let rude = account(root, Some("초보는나가라")).await;
    let host = account(root, Some("달팽이왕")).await;
    let open = |reporter, target, room, reason, text, age| Report {
        reporter,
        target,
        room,
        reason,
        text,
        age,
    };
    let (old, old_match) = report(
        root,
        open(
            first,
            rude,
            false,
            "offensive_nickname",
            Some("초보는나가라"),
            41,
        ),
    )
    .await;
    let (room, room_id) = report(
        root,
        open(
            first,
            host,
            true,
            "offensive_room_name",
            Some("느림보 출입금지 방"),
            26,
        ),
    )
    .await;
    let (recent, _) = report(root, open(second, rude, false, "abusive_play", None, 3)).await;
    let (dismissed, _) = report(root, open(first, rude, false, "abusive_play", None, 30)).await;
    let (actioned, _) = report(
        root,
        open(second, host, false, "cheating_suspected", None, 50),
    )
    .await;
    // Past the 90 days a report is kept, it waits for cleanup and is no longer shown.
    report(
        root,
        open(second, host, false, "abusive_play", None, 91 * 24),
    )
    .await;
    let sanction: Uuid = sqlx::query_scalar("INSERT INTO account_sanctions(account_id,kind,reason_code,starts_at,ends_at,issued_by_operator,issued_at,command_key) VALUES($1,'play_suspension','cheating_suspected',now(),now()+interval '7 days',$2,now(),gen_random_uuid()) RETURNING id")
        .bind(host)
        .bind(owner_id)
        .fetch_one(root)
        .await
        .unwrap();
    // Decided 40 and 28 hours after they came in: 10 and 2 hours ago.
    sqlx::query("UPDATE player_reports SET status='actioned',resolved_at=created_at+interval '40 hours',resolved_by_operator=$2,sanction_id=$3,resolution_reason='cheating_suspected' WHERE id=$1")
        .bind(actioned)
        .bind(owner_id)
        .bind(sanction)
        .execute(root)
        .await
        .unwrap();
    sqlx::query("UPDATE player_reports SET status='dismissed',resolved_at=created_at+interval '28 hours',resolved_by_operator=$2,resolution_reason='insufficient_evidence' WHERE id=$1")
        .bind(dismissed)
        .bind(Uuid::new_v4())
        .execute(root)
        .await
        .unwrap();

    let reply = read(&harness, &mut viewer, "/api/reports").await;
    assert_eq!(reply.status, 200, "{:?}", reply.body);
    let body = reply.body;
    assert_eq!(body["now"], harness.clock.now());
    assert_eq!(
        body["summary"],
        json!({"open": 3, "received_day": 1, "overdue": 1, "by_reason": [
            {"reason": "offensive_nickname", "open": 1},
            {"reason": "offensive_room_name", "open": 1},
            {"reason": "abusive_play", "open": 1},
            {"reason": "cheating_suspected", "open": 0},
        ], "resolved_month": 2, "resolution_p90": 40 * 3600})
    );
    // The menu badge and the dashboard count the same queue without listing it.
    let summary = viewer.refresh("/api/reports/summary").await.ok();
    assert_eq!(summary, body["summary"]);
    let dashboard = viewer.get("/api/dashboard").await.ok();
    assert_eq!(dashboard["reports"], body["summary"]);
    assert_eq!(
        ids(&body),
        [old, room, recent].map(|id| id.to_string()).to_vec()
    );
    assert_eq!(body["next"], Value::Null);
    let row = &body["reports"][0];
    let created = row["created_at"].as_i64().unwrap();
    assert_eq!(
        *row,
        json!({"id": old, "reason": "offensive_nickname", "context_kind": "match",
               "context_id": old_match, "target_id": rude, "target_nickname": "초보는나가라",
               "reported_text": "초보는나가라", "created_at": created, "status": "open",
               "resolved_at": null, "resolution": null, "resolved_by": null,
               "target_reports": 3})
    );
    assert_eq!(body["reports"][1]["context_id"], json!(room_id));
    assert_eq!(body["reports"][1]["context_kind"], "room");
    let text = body.to_string();
    for reporter in [first, second] {
        assert!(!text.contains(&reporter.to_string()));
    }
    assert!(!text.contains("고발자"));

    let actioned_page = read(&harness, &mut viewer, "/api/reports?status=actioned")
        .await
        .body;
    assert_eq!(ids(&actioned_page), [actioned.to_string()]);
    let row = &actioned_page["reports"][0];
    assert_eq!(
        row["resolution"],
        json!({"outcome": "actioned", "reason": "cheating_suspected", "sanction_id": sanction})
    );
    assert_eq!(row["resolved_by"], "첫 관리자");
    assert!(row["resolved_at"].as_i64().unwrap() > row["created_at"].as_i64().unwrap());
    // The summary is about the whole queue, whatever the page shows.
    assert_eq!(actioned_page["summary"]["open"], 3);
    let dismissed_page = read(&harness, &mut viewer, "/api/reports?status=dismissed")
        .await
        .body;
    assert_eq!(ids(&dismissed_page), [dismissed.to_string()]);
    assert_eq!(
        dismissed_page["reports"][0]["resolution"],
        json!({"outcome": "dismissed", "reason": "insufficient_evidence"})
    );
    // An operator who is no longer on the list is nobody.
    assert_eq!(dismissed_page["reports"][0]["resolved_by"], Value::Null);
    let all = read(&harness, &mut viewer, "/api/reports?status=all")
        .await
        .body;
    assert_eq!(
        ids(&all),
        [recent, room, dismissed, old, actioned]
            .map(|id| id.to_string())
            .to_vec()
    );
    let abusive = read(
        &harness,
        &mut viewer,
        "/api/reports?status=all&reason=abusive_play",
    )
    .await
    .body;
    assert_eq!(
        ids(&abusive),
        [recent, dismissed].map(|id| id.to_string()).to_vec()
    );

    // Twenty to a page, oldest open first, and the cursor carries on where the page stopped.
    let spammer = account(root, Some("도배")).await;
    for hours in 0..20 {
        report(
            root,
            open(spammer, host, false, "abusive_play", None, hours),
        )
        .await;
    }
    let page = read(&harness, &mut viewer, "/api/reports").await.body;
    let shown = ids(&page);
    assert_eq!(shown.len(), 20);
    assert_eq!(shown[..2], [old.to_string(), room.to_string()]);
    let next = page["next"].as_str().unwrap().to_owned();
    let rest = read(&harness, &mut viewer, &format!("/api/reports?after={next}"))
        .await
        .body;
    let more = ids(&rest);
    assert_eq!(more.len(), 3);
    assert_eq!(rest["next"], Value::Null);
    assert!(more.iter().all(|id| !shown.contains(id)));
    assert_eq!(page["summary"]["open"], 23);

    for query in [
        "status=closed",
        "reason=rude",
        "after=garbage",
        "after=1800000000:not-a-uuid",
        "page=2",
    ] {
        read(&harness, &mut viewer, &format!("/api/reports?{query}"))
            .await
            .error(400, "invalid");
    }
    sqlx::raw_sql("UPDATE service_recovery_control SET state='quarantined'")
        .execute(root)
        .await
        .unwrap();
    read(&harness, &mut viewer, "/api/reports")
        .await
        .error(423, "quarantined");
    read(&harness, &mut viewer, "/api/reports/summary")
        .await
        .error(423, "quarantined");
    harness.close().await;
}

#[tokio::test]
#[ignore = "requires real PostgreSQL; executed in database CI"]
async fn the_time_to_decide_is_the_ninetieth_percentile_of_the_last_thirty_days() {
    let harness = Harness::new().await;
    let root = &harness.root;
    activate(root).await;
    let mut viewer = harness.owner().await;
    let (reporter, target) = (
        account(root, Some("고발자")).await,
        account(root, Some("대상")).await,
    );
    let summary = |body: Value| {
        (
            body["resolved_month"].clone(),
            body["resolution_p90"].clone(),
        )
    };
    // Nothing decided yet is no figure, not a figure of zero.
    report(
        root,
        Report {
            reporter,
            target,
            room: false,
            reason: "abusive_play",
            text: None,
            age: 60,
        },
    )
    .await;
    assert_eq!(
        summary(
            read(&harness, &mut viewer, "/api/reports/summary")
                .await
                .ok()
        ),
        (json!(0), Value::Null)
    );
    // (hours from receipt to decision, days since the decision)
    let decided = (1..=9).map(|hours| (hours, 0)).chain([(10, 29), (100, 31)]);
    for (hours, days_ago) in decided {
        let (id, _) = report(
            root,
            Report {
                reporter,
                target,
                room: false,
                reason: "abusive_play",
                text: None,
                age: days_ago * 24 + hours + 1,
            },
        )
        .await;
        sqlx::query("UPDATE player_reports SET status='dismissed',resolved_at=created_at+$2*interval '1 hour',resolved_by_operator=gen_random_uuid(),resolution_reason='no_violation' WHERE id=$1")
            .bind(id)
            .bind(hours as f64)
            .execute(root)
            .await
            .unwrap();
    }
    // Ten decisions in the 30 days, nearest rank: the ninth is 9 hours. The open report and the
    // decision of 31 days ago are left out; with it, the figure would be 10 hours.
    let body = read(&harness, &mut viewer, "/api/reports/summary")
        .await
        .ok();
    assert_eq!(summary(body.clone()), (json!(10), json!(9 * 3600)));
    assert_eq!((&body["open"], &body["overdue"]), (&json!(1), &json!(1)));
    let queue = read(&harness, &mut viewer, "/api/reports").await.ok();
    assert_eq!(queue["summary"], body);
    harness.close().await;
}
