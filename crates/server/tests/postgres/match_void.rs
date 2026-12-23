use super::ops_commands::Fresh;
use super::*;
use liar_ops_protocol::{
    Role,
    commands::{CommandRequest, CommandResult, OpsActor, OpsCommand, VoidReason},
};
use liar_protocol::{
    game::{Outcome, PublicEndReason},
    results::ResultStats,
};
use liar_server::{
    online::{
        ActiveRace, FinishedRace, PgJournalRuntime, PgResultRepository, RacePlayerResult,
        ResultRepository, SaveResult,
    },
    operations::*,
    results::{PgResultReader, ResultReader},
};
use serde_json::json;
use std::sync::atomic::{AtomicI64, Ordering};

const NOW: i64 = 1_800_000_000;
const OWNER: Uuid = Uuid::from_u128(0x1111_2222_3333_4444_8555_6666_7777_8888);

struct Clock(AtomicI64);
impl AuthClock for Clock {
    fn now(&self) -> i64 {
        self.0.load(Ordering::SeqCst)
    }
}

fn voided(mut result: liar_server::online::FinishedMatch) -> liar_server::online::FinishedMatch {
    result.reason = PublicEndReason::OperatorVoid;
    result.ended_ms = 41_000;
    for player in &mut result.players {
        player.outcome = Outcome::Abort;
    }
    result
}

#[tokio::test]
#[ignore = "requires real PostgreSQL; executed in database CI"]
async fn a_voided_match_is_stored_and_read_back_like_an_abort_with_its_own_reason() {
    let pool = auth_pool().await;
    let clock = Arc::new(Clock(AtomicI64::new(NOW)));
    let human = super::personal::participant(&pool, NOW).await;
    let writer = PgResultRepository::new(pool.clone(), clock.clone());
    let finished = voided(super::online::finished([Some(human.account), None]));
    assert_eq!(writer.save(finished.clone()).await, Ok(SaveResult::Saved));
    assert_eq!(
        writer.save(finished.clone()).await,
        Ok(SaveResult::Duplicate)
    );
    let view = PgResultReader::new(pool.clone(), clock.clone())
        .read(human.account, finished.id)
        .await
        .unwrap()
        .unwrap()
        .project(human.account, finished.id)
        .unwrap();
    let wire = serde_json::to_value(view).unwrap();
    assert_eq!(
        wire["result"],
        json!({"reason": "operator_void", "outcome": "abort", "completed": false})
    );
    assert_eq!(wire["end_elapsed_ms"], 41_000);
    let event: (String, String) = sqlx::query_as(
        "SELECT end_reason, opponent_type FROM product_events WHERE online_match_id=$1",
    )
    .bind(finished.id)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(event, ("operator_void".into(), "bot".into()));
    // A stored void that names a winner is not shown as anything.
    let mut winning = voided(super::online::finished([Some(human.account), None]));
    winning.players[0].outcome = Outcome::Win;
    writer.save(winning.clone()).await.unwrap();
    let corrupt = PgResultReader::new(pool.clone(), clock.clone())
        .read(human.account, winning.id)
        .await;
    assert_eq!(
        corrupt.map(|_| ()),
        Err(liar_protocol::results::ResultError::Unavailable)
    );

    // A voided round keeps no places and counts as aborted for everyone in it.
    let owner = PgJournalRuntime::claim(pool.clone(), clock.clone())
        .await
        .unwrap();
    let mut members = Vec::new();
    for _ in 0..3 {
        members.push(super::personal::participant(&pool, NOW).await.account);
    }
    let active = ActiveRace {
        id: Uuid::new_v4(),
        room_id: Uuid::new_v4(),
        rules_hash: liar_core::rules::RulesSnapshot::bundled().hash.clone(),
        accounts: members.clone(),
    };
    assert_eq!(
        owner.register_race(active.clone()).await,
        Ok(SaveResult::Saved)
    );
    assert_eq!(owner.start_race(active.id).await, Ok(SaveResult::Saved));
    let race = FinishedRace {
        id: active.id,
        room_id: active.room_id,
        rules_hash: active.rules_hash.clone(),
        seed: [46; 8],
        ended_ms: 9_000,
        reason: PublicEndReason::OperatorVoid,
        players: members
            .iter()
            .map(|&account| RacePlayerResult {
                account,
                rank: None,
                forfeited: false,
                stats: ResultStats {
                    opened_safe: 10,
                    mistakes: 0,
                    accusation_attempts: 0,
                    correct_accusations: 0,
                },
            })
            .collect(),
    };
    assert_eq!(owner.save_race(race).await, Ok(SaveResult::Saved));
    let stored: String = sqlx::query_scalar("SELECT reason FROM online_match_results WHERE id=$1")
        .bind(active.id)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(stored, "operator_void");
    let seats: Vec<(String, Option<i16>)> = sqlx::query_as(
        "SELECT outcome, rank FROM online_match_players WHERE match_id=$1 ORDER BY seat",
    )
    .bind(active.id)
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(seats, vec![("abort".into(), None); 3]);
    drop(owner);
    close_auth_pool(pool).await;
}

fn void(key: Uuid, match_id: Uuid) -> Accepted {
    let request = CommandRequest {
        command_key: key,
        actor: OpsActor {
            operator_id: OWNER,
            role: Role::Owner,
        },
        command: OpsCommand::MatchVoid {
            match_id,
            reason: VoidReason::StuckMatch,
        },
    };
    let digest = command_digest(&request);
    Accepted { request, digest }
}

#[tokio::test]
#[ignore = "requires real PostgreSQL; executed in database CI"]
async fn a_match_gone_from_memory_is_judged_by_its_stored_result() {
    let db = Fresh::create().await;
    let store = PgCommands::new(db.serving.clone());
    let writer = PgResultRepository::new(db.root.clone(), Arc::new(Clock(AtomicI64::new(NOW))));
    let human = db.account(Some("Player")).await;
    let ended = super::online::finished([Some(human), None]);
    writer.save(ended.clone()).await.unwrap();
    let by_operator = voided(super::online::finished([Some(human), None]));
    writer.save(by_operator.clone()).await.unwrap();
    async fn answer(store: &PgCommands, id: Uuid) -> (CommandResult, Option<Uuid>) {
        let missing: MemoryEffect = Box::new(|| Box::pin(async { Ok(CommandResult::NotFound) }));
        let receipt = store
            .apply_in_memory(void(Uuid::new_v4(), id), missing)
            .await
            .unwrap()
            .receipt;
        (receipt.result, receipt.result_ref)
    }
    assert_eq!(
        answer(&store, by_operator.id).await,
        (CommandResult::Unchanged, Some(by_operator.id))
    );
    assert_eq!(
        answer(&store, ended.id).await,
        (CommandResult::Conflict, Some(ended.id))
    );
    assert_eq!(
        answer(&store, Uuid::new_v4()).await,
        (CommandResult::NotFound, None)
    );
    // What the match itself answered is kept; storage is read only when memory had nothing.
    let held: MemoryEffect = Box::new(|| Box::pin(async { Ok(CommandResult::Applied) }));
    let receipt = store
        .apply_in_memory(void(Uuid::new_v4(), ended.id), held)
        .await
        .unwrap()
        .receipt;
    assert_eq!(receipt.result, CommandResult::Applied);
    db.drop().await;
}
