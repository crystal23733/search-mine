use super::ops_commands::Fresh;
use super::*;
use liar_ops_protocol::{
    Role,
    commands::{
        ActionReason, CommandRequest, CommandResult, DismissReason, OpsActor, OpsCommand,
        ReportResolution, SanctionDuration,
    },
};
use liar_server::operations::*;
use std::sync::atomic::{AtomicUsize, Ordering};

const MODERATOR: Uuid = Uuid::from_u128(0x1111_2222_3333_4444_8555_6666_7777_8888);

fn moderator(key: Uuid, command: OpsCommand) -> Accepted {
    let request = CommandRequest {
        command_key: key,
        actor: OpsActor {
            operator_id: MODERATOR,
            role: Role::Moderator,
        },
        command,
    };
    let digest = command_digest(&request);
    Accepted { request, digest }
}

async fn report(db: &Fresh, reporter: Uuid, target: Uuid) -> Uuid {
    sqlx::query_scalar("INSERT INTO player_reports(id,reporter_account_id,target_account_id,context_kind,context_id,reason_code,reported_text) VALUES(gen_random_uuid(),$1,$2,'room',gen_random_uuid(),'offensive_room_name','Rude Room') RETURNING id")
        .bind(reporter)
        .bind(target)
        .fetch_one(&db.root)
        .await
        .unwrap()
}

async fn suspended(store: &PgCommands, account_id: Uuid) -> Uuid {
    store
        .apply(moderator(
            Uuid::new_v4(),
            OpsCommand::AccountSuspend {
                account_id,
                duration: SanctionDuration::Days1,
                reason: ActionReason::AbusivePlay,
            },
        ))
        .await
        .unwrap()
        .receipt
        .result_ref
        .unwrap()
}

fn resolve(report_id: Uuid, resolution: ReportResolution) -> OpsCommand {
    OpsCommand::ReportResolve {
        report_id,
        resolution,
    }
}
fn actioned(sanction_id: Option<Uuid>) -> ReportResolution {
    ReportResolution::Actioned {
        reason: ActionReason::AbusivePlay,
        sanction_id,
    }
}
fn dismissed() -> ReportResolution {
    ReportResolution::Dismissed {
        reason: DismissReason::NoViolation,
    }
}

type Handling = (
    String,
    Option<i64>,
    Option<Uuid>,
    Option<Uuid>,
    Option<String>,
);
async fn handling(db: &Fresh, id: Uuid) -> Handling {
    sqlx::query_as("SELECT status, floor(EXTRACT(EPOCH FROM resolved_at))::bigint, resolved_by_operator, sanction_id, resolution_reason FROM player_reports WHERE id=$1")
        .bind(id)
        .fetch_one(&db.root)
        .await
        .unwrap()
}

#[tokio::test]
#[ignore = "requires real PostgreSQL; executed in database CI"]
async fn a_report_is_resolved_once_and_linked_only_to_a_measure_on_its_target() {
    let db = Fresh::create().await;
    let store = PgCommands::new(db.serving.clone());
    let reporter = db.account(Some("Reporter")).await;
    let target = db.account(Some("Target")).await;
    let other = db.account(Some("Other")).await;
    let first = report(&db, reporter, target).await;
    let theirs = suspended(&store, target).await;
    let elsewhere = suspended(&store, other).await;
    let missing = store
        .apply(moderator(
            Uuid::new_v4(),
            resolve(Uuid::new_v4(), dismissed()),
        ))
        .await
        .unwrap()
        .receipt;
    assert_eq!(
        (missing.result, missing.result_ref),
        (CommandResult::NotFound, None)
    );
    // A measure on someone else, or none at all, links nothing and changes nothing.
    for sanction in [elsewhere, Uuid::new_v4()] {
        let refused = store
            .apply(moderator(
                Uuid::new_v4(),
                resolve(first, actioned(Some(sanction))),
            ))
            .await
            .unwrap()
            .receipt;
        assert_eq!(
            (refused.result, refused.result_ref),
            (CommandResult::Conflict, Some(first))
        );
        assert_eq!(handling(&db, first).await.0, "open");
    }
    let key = Uuid::new_v4();
    let applied = store
        .apply(moderator(key, resolve(first, actioned(Some(theirs)))))
        .await
        .unwrap();
    assert!(applied.fresh);
    assert_eq!(
        (applied.receipt.result, applied.receipt.result_ref),
        (CommandResult::Applied, Some(first))
    );
    let (status, resolved_at, by, sanction, reason) = handling(&db, first).await;
    assert_eq!(
        (status.as_str(), by, sanction, reason.as_deref()),
        (
            "actioned",
            Some(MODERATOR),
            Some(theirs),
            Some("abusive_play")
        )
    );
    assert!(resolved_at.is_some());
    let retried = store
        .apply(moderator(key, resolve(first, actioned(Some(theirs)))))
        .await
        .unwrap();
    assert_eq!((retried.fresh, retried.receipt), (false, applied.receipt));
    for (resolution, expected) in [
        (actioned(Some(theirs)), CommandResult::Unchanged),
        (actioned(None), CommandResult::Conflict),
        (dismissed(), CommandResult::Conflict),
    ] {
        let answer = store
            .apply(moderator(Uuid::new_v4(), resolve(first, resolution)))
            .await
            .unwrap()
            .receipt;
        assert_eq!(answer.result, expected);
    }
    assert_eq!(handling(&db, first).await.3, Some(theirs));

    let second = report(&db, reporter, target).await;
    let dismissal = store
        .apply(moderator(Uuid::new_v4(), resolve(second, dismissed())))
        .await
        .unwrap()
        .receipt;
    assert_eq!(dismissal.result, CommandResult::Applied);
    let (status, _, _, sanction, reason) = handling(&db, second).await;
    assert_eq!(
        (status.as_str(), sanction, reason.as_deref()),
        ("dismissed", None, Some("no_violation"))
    );
    // A measure removed later leaves the resolution without its link.
    sqlx::query("DELETE FROM account_sanctions WHERE id=$1")
        .bind(theirs)
        .execute(&db.root)
        .await
        .unwrap();
    assert_eq!(handling(&db, first).await.0, "actioned");
    assert_eq!(handling(&db, first).await.3, None);
    db.drop().await;
}

#[tokio::test]
#[ignore = "requires real PostgreSQL; executed in database CI"]
async fn a_memory_command_runs_only_without_a_receipt_and_keeps_one_per_key() {
    let db = Fresh::create().await;
    let store = Arc::new(PgCommands::new(db.serving.clone()));
    let room = Uuid::new_v4();
    let close = |key| {
        moderator(
            key,
            OpsCommand::RoomClose {
                room_id: room,
                reason: ActionReason::OffensiveRoomName,
            },
        )
    };
    let runs = Arc::new(AtomicUsize::new(0));
    let effect = |answer: CommandResult| -> MemoryEffect {
        let runs = runs.clone();
        Box::new(move || {
            runs.fetch_add(1, Ordering::SeqCst);
            Box::pin(async move { Ok(answer) })
        })
    };
    let key = Uuid::new_v4();
    let first = store
        .apply_in_memory(close(key), effect(CommandResult::Applied))
        .await
        .unwrap();
    assert!(first.fresh);
    assert_eq!(
        (
            first.receipt.kind.as_str(),
            first.receipt.result,
            first.receipt.result_ref
        ),
        ("room_close", CommandResult::Applied, Some(room))
    );
    let again = store
        .apply_in_memory(close(key), effect(CommandResult::Unchanged))
        .await
        .unwrap();
    assert_eq!((again.fresh, again.receipt), (false, first.receipt.clone()));
    let mut other = close(key);
    other.request.command = OpsCommand::RoomResetName {
        room_id: room,
        reason: ActionReason::OffensiveRoomName,
    };
    other.digest = command_digest(&other.request);
    assert_eq!(
        store
            .apply_in_memory(other, effect(CommandResult::Applied))
            .await,
        Err(StoreRefusal::KeyReused)
    );
    assert_eq!(runs.load(Ordering::SeqCst), 1);
    assert_eq!(
        store.receipt(key).await.unwrap(),
        Some(first.receipt.clone())
    );
    let gone = store
        .apply_in_memory(close(Uuid::new_v4()), effect(CommandResult::NotFound))
        .await
        .unwrap()
        .receipt;
    assert_eq!(
        (gone.result, gone.result_ref),
        (CommandResult::NotFound, None)
    );
    // An effect that could not run leaves no receipt, so the key can be tried again.
    let key = Uuid::new_v4();
    assert_eq!(
        store
            .apply_in_memory(
                close(key),
                Box::new(|| Box::pin(async { Err(StoreRefusal::Unavailable) })),
            )
            .await,
        Err(StoreRefusal::Unavailable)
    );
    assert_eq!(store.receipt(key).await.unwrap(), None);

    // The same key at once: the attempts wait for each other, so the effect runs once and
    // every answer is its receipt.
    let key = Uuid::new_v4();
    let order = Arc::new(AtomicUsize::new(0));
    let attempts = (0..4).map(|_| {
        let store = store.clone();
        let order = order.clone();
        let accepted = close(key);
        tokio::spawn(async move {
            let effect: MemoryEffect = Box::new(move || {
                let answer = if order.fetch_add(1, Ordering::SeqCst) == 0 {
                    CommandResult::Applied
                } else {
                    CommandResult::Unchanged
                };
                Box::pin(async move { Ok(answer) })
            });
            store
                .apply_in_memory(accepted, effect)
                .await
                .unwrap()
                .receipt
        })
    });
    let answers = futures_util::future::join_all(attempts).await;
    let answers: Vec<_> = answers.into_iter().map(Result::unwrap).collect();
    assert!(answers.iter().all(|answer| *answer == answers[0]));
    assert_eq!(answers[0].result, CommandResult::Applied);
    assert_eq!(order.load(Ordering::SeqCst), 1);
    let kept: i64 =
        sqlx::query_scalar("SELECT count(*) FROM ops_command_receipts WHERE command_key=$1")
            .bind(key)
            .fetch_one(&db.root)
            .await
            .unwrap();
    assert_eq!(kept, 1);
    db.drop().await;
}

#[tokio::test]
#[ignore = "requires real PostgreSQL; executed in database CI"]
async fn a_resolution_reason_belongs_to_its_outcome_and_only_to_a_resolved_report() {
    let db = Fresh::create().await;
    let reporter = db.account(Some("Reporter")).await;
    let target = db.account(Some("Target")).await;
    let id = report(&db, reporter, target).await;
    for (status, reason) in [
        ("open", Some("no_violation")),
        ("dismissed", None),
        ("dismissed", Some("abusive_play")),
        ("actioned", Some("no_violation")),
        ("actioned", Some("spam")),
    ] {
        let refused = sqlx::query("UPDATE player_reports SET status=$2, resolution_reason=$3, resolved_at=CASE WHEN $2='open' THEN NULL ELSE now() END, resolved_by_operator=CASE WHEN $2='open' THEN NULL ELSE gen_random_uuid() END WHERE id=$1")
            .bind(id)
            .bind(status)
            .bind(reason)
            .execute(&db.serving)
            .await;
        assert!(refused.is_err(), "{status} {reason:?}");
    }
    sqlx::query("UPDATE player_reports SET status='dismissed', resolution_reason='insufficient_evidence', resolved_at=now(), resolved_by_operator=gen_random_uuid() WHERE id=$1")
        .bind(id)
        .execute(&db.serving)
        .await
        .unwrap();
    db.drop().await;
}
