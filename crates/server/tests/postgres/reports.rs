use super::ops_commands::Fresh;
use super::*;
use liar_protocol::sanctions::RestrictionReason;
use liar_server::events::EventRetentionStore;
use liar_server::operations::PgCommandRetention;
use liar_server::reports::{Filed, PgReportStore, ReportStore, Submission};

/// A finished match `hours` ago. `room` marks a multiplayer round, where nicknames show.
async fn result(db: &Fresh, hours: i64, room: bool, seats: &[Option<Uuid>]) -> Uuid {
    let id = Uuid::new_v4();
    sqlx::query("INSERT INTO online_match_results(id,rules_hash,end_elapsed_ms,reason,recorded_at,seed_expires_at,room_id,participant_count) VALUES($1,$2,1000,'clear',now()-$3*interval '1 hour',now()+interval '7 days',$4,$5)")
        .bind(id)
        .bind("a".repeat(64))
        .bind(hours as f64)
        .bind(room.then(Uuid::new_v4))
        .bind(seats.len() as i16)
        .execute(&db.root)
        .await
        .unwrap();
    for (seat, account) in seats.iter().enumerate() {
        sqlx::query("INSERT INTO online_match_players(match_id,seat,account_id,is_bot,outcome,opened_safe,mistakes,accusations,correct_accusations,participant_count) VALUES($1,$2,$3,$4,'draw',0,0,0,0,$5)")
            .bind(id)
            .bind(seat as i16)
            .bind(*account)
            .bind(account.is_none())
            .bind(seats.len() as i16)
            .execute(&db.root)
            .await
            .unwrap();
    }
    id
}
fn played(reporter: Uuid, match_id: Uuid, seat: u8, reason: RestrictionReason) -> Submission {
    Submission::Match {
        reporter,
        match_id,
        seat,
        reason,
    }
}
fn roomed(reporter: Uuid, room_id: Uuid, target: Uuid) -> Submission {
    Submission::Room {
        reporter,
        room_id,
        target,
        reason: RestrictionReason::OffensiveRoomName,
        text: "Rude Room".into(),
    }
}
async fn rows(db: &Fresh) -> Vec<(Uuid, Uuid, String, Uuid, String, Option<String>, String)> {
    sqlx::query_as("SELECT reporter_account_id,target_account_id,context_kind,context_id,reason_code,reported_text,status FROM player_reports ORDER BY created_at,id")
        .fetch_all(&db.root)
        .await
        .unwrap()
}

#[tokio::test]
#[ignore = "requires real PostgreSQL; executed in database CI"]
async fn a_match_report_needs_both_people_in_a_result_saved_within_a_day() {
    let db = Fresh::create().await;
    let store = PgReportStore::new(db.serving.clone());
    let reporter = db.account(Some("Reporter")).await;
    let target = db.account(Some("Rude Name")).await;
    let stranger = db.account(Some("Stranger")).await;
    let unnamed = db.account(None).await;
    let duel = result(&db, 1, false, &[Some(reporter), Some(target)]).await;
    let round = result(
        &db,
        23,
        true,
        &[Some(reporter), Some(target), None, Some(unnamed)],
    )
    .await;
    let old = result(&db, 25, false, &[Some(reporter), Some(target)]).await;
    use RestrictionReason::*;
    assert_eq!(
        store.file(played(reporter, duel, 1, AbusivePlay)).await,
        Ok(Filed::Accepted)
    );
    assert_eq!(
        store
            .file(played(reporter, round, 1, OffensiveNickname))
            .await,
        Ok(Filed::Accepted)
    );
    for refused in [
        // A one-on-one match never showed the opponent's nickname.
        played(reporter, duel, 1, OffensiveNickname),
        played(reporter, duel, 0, CheatingSuspected),
        played(stranger, duel, 1, AbusivePlay),
        played(reporter, old, 1, AbusivePlay),
        played(reporter, round, 2, AbusivePlay),
        played(reporter, round, 3, OffensiveNickname),
        played(reporter, round, 3, OffensiveRoomName),
        played(reporter, duel, 5, AbusivePlay),
        played(reporter, Uuid::new_v4(), 1, AbusivePlay),
    ] {
        assert_eq!(store.file(refused).await, Ok(Filed::NotFound));
    }
    assert_eq!(
        rows(&db).await,
        [
            (
                reporter,
                target,
                "match".into(),
                duel,
                "abusive_play".into(),
                None,
                "open".into()
            ),
            (
                reporter,
                target,
                "match".into(),
                round,
                "offensive_nickname".into(),
                Some("Rude Name".into()),
                "open".into()
            ),
        ]
    );
    // Nothing reports the outcome to anyone, and no measure follows from reports alone.
    let measures: i64 = sqlx::query_scalar("SELECT count(*) FROM account_sanctions")
        .fetch_one(&db.root)
        .await
        .unwrap();
    assert_eq!(measures, 0);
    db.drop().await;
}

#[tokio::test]
#[ignore = "requires real PostgreSQL; executed in database CI"]
async fn the_same_context_is_one_report_and_the_eleventh_new_one_in_a_day_is_refused() {
    let db = Fresh::create().await;
    let store = PgReportStore::new(db.serving.clone());
    let reporter = db.account(Some("Reporter")).await;
    let target = db.account(Some("Host")).await;
    let room = Uuid::new_v4();
    // Someone seen in the room whose account is gone by now is not there to report.
    assert_eq!(
        store.file(roomed(reporter, room, Uuid::new_v4())).await,
        Ok(Filed::NotFound)
    );
    assert_eq!(
        store.file(roomed(reporter, room, target)).await,
        Ok(Filed::Accepted)
    );
    let again = Submission::Room {
        reporter,
        room_id: room,
        target,
        reason: RestrictionReason::OffensiveNickname,
        text: "Host".into(),
    };
    assert_eq!(store.file(again).await, Ok(Filed::Accepted));
    assert_eq!(rows(&db).await.len(), 1);
    assert_eq!(rows(&db).await[0].4, "offensive_room_name");
    for _ in 1..10 {
        assert_eq!(
            store.file(roomed(reporter, Uuid::new_v4(), target)).await,
            Ok(Filed::Accepted)
        );
    }
    assert_eq!(
        store.file(roomed(reporter, Uuid::new_v4(), target)).await,
        Ok(Filed::LimitReached)
    );
    // A repeat of a kept report is still received at the limit.
    assert_eq!(
        store.file(roomed(reporter, room, target)).await,
        Ok(Filed::Accepted)
    );
    assert_eq!(rows(&db).await.len(), 10);
    // Reports older than a day leave room for new ones.
    sqlx::query(
        "UPDATE player_reports SET created_at=now()-interval '25 hours' WHERE context_id=$1",
    )
    .bind(room)
    .execute(&db.root)
    .await
    .unwrap();
    assert_eq!(
        store.file(roomed(reporter, Uuid::new_v4(), target)).await,
        Ok(Filed::Accepted)
    );
    // Someone else's limit is their own.
    let other = db.account(Some("Other")).await;
    assert_eq!(
        store.file(roomed(other, room, target)).await,
        Ok(Filed::Accepted)
    );
    db.drop().await;
}

#[tokio::test]
#[ignore = "requires real PostgreSQL; executed in database CI"]
async fn reports_sent_at_once_by_one_person_stop_at_the_limit() {
    let db = Fresh::create().await;
    let store = Arc::new(PgReportStore::new(db.serving.clone()));
    let reporter = db.account(Some("Reporter")).await;
    let target = db.account(Some("Host")).await;
    let tasks: Vec<_> = (0..16)
        .map(|_| {
            let store = store.clone();
            tokio::spawn(async move { store.file(roomed(reporter, Uuid::new_v4(), target)).await })
        })
        .collect();
    let mut accepted = 0;
    for task in tasks {
        match task.await.unwrap() {
            Ok(Filed::Accepted) => accepted += 1,
            Ok(Filed::LimitReached) => {}
            other => panic!("{other:?}"),
        }
    }
    assert_eq!(accepted, 10);
    assert_eq!(rows(&db).await.len(), 10);
    db.drop().await;
}

#[tokio::test]
#[ignore = "requires real PostgreSQL; executed in database CI"]
async fn reports_go_with_either_account_and_ninety_days_after_they_were_made() {
    let db = Fresh::create().await;
    let store = PgReportStore::new(db.serving.clone());
    let reporter = db.account(Some("Reporter")).await;
    let target = db.account(Some("Host")).await;
    let gone = db.account(Some("Gone")).await;
    let (kept, aged) = (Uuid::new_v4(), Uuid::new_v4());
    for room in [kept, aged] {
        assert_eq!(
            store.file(roomed(reporter, room, target)).await,
            Ok(Filed::Accepted)
        );
    }
    assert_eq!(
        store.file(roomed(reporter, Uuid::new_v4(), gone)).await,
        Ok(Filed::Accepted)
    );
    assert_eq!(
        store.file(roomed(gone, Uuid::new_v4(), target)).await,
        Ok(Filed::Accepted)
    );
    sqlx::query("DELETE FROM auth_accounts WHERE id=$1")
        .bind(gone)
        .execute(&db.serving)
        .await
        .unwrap();
    assert_eq!(rows(&db).await.len(), 2);
    sqlx::query(
        "UPDATE player_reports SET created_at=now()-interval '91 days' WHERE context_id=$1",
    )
    .bind(aged)
    .execute(&db.root)
    .await
    .unwrap();
    let retention = PgCommandRetention::new(db.serving.clone());
    while retention
        .reap(Duration::from_secs(2))
        .await
        .unwrap()
        .has_more
    {}
    assert_eq!(
        rows(&db)
            .await
            .into_iter()
            .map(|row| row.3)
            .collect::<Vec<_>>(),
        [kept]
    );
    db.drop().await;
}

#[tokio::test]
#[ignore = "requires real PostgreSQL; executed in database CI"]
async fn the_table_keeps_only_well_formed_reports_and_the_serving_role_cannot_rewrite_them() {
    let db = Fresh::create().await;
    let reporter = db.account(Some("Reporter")).await;
    let target = db.account(Some("Host")).await;
    let insert = |by: Uuid, of: Uuid, reason: &'static str, text: Option<&'static str>| {
        sqlx::query("INSERT INTO player_reports(id,reporter_account_id,target_account_id,context_kind,context_id,reason_code,reported_text) VALUES(gen_random_uuid(),$1,$2,'room',gen_random_uuid(),$3,$4)")
            .bind(by)
            .bind(of)
            .bind(reason)
            .bind(text)
    };
    for (by, of, reason, text) in [
        (reporter, reporter, "abusive_play", None),
        (reporter, target, "spam", None),
        (reporter, target, "offensive_nickname", None),
        (reporter, target, "abusive_play", Some("Text")),
        (reporter, target, "offensive_room_name", Some("")),
    ] {
        assert!(
            insert(by, of, reason, text)
                .execute(&db.serving)
                .await
                .is_err()
        );
    }
    insert(reporter, target, "offensive_room_name", Some("Rude Room"))
        .execute(&db.serving)
        .await
        .unwrap();
    for statement in [
        "UPDATE player_reports SET reason_code='abusive_play',reported_text=NULL",
        "UPDATE player_reports SET target_account_id=reporter_account_id",
        "UPDATE player_reports SET created_at=now()",
    ] {
        assert!(
            sqlx::query(statement).execute(&db.serving).await.is_err(),
            "{statement}"
        );
    }
    db.drop().await;
}
