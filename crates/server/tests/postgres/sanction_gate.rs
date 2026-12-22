use super::*;
use liar_protocol::sanctions::{AccountRestriction, RestrictionKind, RestrictionReason};
use liar_server::sanctions::{PgSanctionGate, SanctionGate};

async fn account(pool: &sqlx::PgPool) -> Uuid {
    let id = Uuid::new_v4();
    sqlx::query("INSERT INTO auth_accounts(id,nickname,created_at,last_seen_at) VALUES($1,'Player',now(),now())")
        .bind(id)
        .execute(pool)
        .await
        .unwrap();
    id
}

/// `ends` in seconds from now; None is a measure without an end.
async fn measure(
    pool: &sqlx::PgPool,
    account: Uuid,
    kind: &str,
    reason: &str,
    ends: Option<i64>,
) -> Uuid {
    sqlx::query_scalar("INSERT INTO account_sanctions(account_id,kind,reason_code,starts_at,ends_at,issued_by_operator,issued_at,command_key) VALUES($1,$2,$3,now()-interval '1 day',now()+$4*interval '1 second',gen_random_uuid(),now()-interval '1 day',gen_random_uuid()) RETURNING id")
        .bind(account)
        .bind(kind)
        .bind(reason)
        .bind(ends.map(|seconds| seconds as f64))
        .fetch_one(pool)
        .await
        .unwrap()
}

async fn ends_in(pool: &sqlx::PgPool, seconds: i64) -> i64 {
    sqlx::query_scalar("SELECT floor(EXTRACT(EPOCH FROM now()+$1*interval '1 second'))::bigint")
        .bind(seconds as f64)
        .fetch_one(pool)
        .await
        .unwrap()
}

#[tokio::test]
#[ignore = "requires real PostgreSQL; executed in database CI"]
async fn the_gate_reports_the_suspension_that_ends_last_and_nothing_else() {
    let pool = auth_pool().await;
    let gate = PgSanctionGate::new(pool.clone());
    let player = account(&pool).await;
    assert_eq!(gate.play_restriction(player).await, Ok(None));
    // Measures that do not keep anyone from play.
    measure(&pool, player, "ranking_exclusion", "abusive_play", None).await;
    sqlx::query("INSERT INTO account_sanctions(account_id,kind,reason_code,starts_at,ends_at,issued_by_operator,issued_at,command_key) VALUES($1,'nickname_reset','offensive_nickname',now(),now(),gen_random_uuid(),now(),gen_random_uuid())")
        .bind(player)
        .execute(&pool)
        .await
        .unwrap();
    measure(&pool, player, "play_suspension", "abusive_play", Some(-60)).await;
    assert_eq!(gate.play_restriction(player).await, Ok(None));
    measure(
        &pool,
        player,
        "play_suspension",
        "offensive_room_name",
        Some(3600),
    )
    .await;
    let week = measure(
        &pool,
        player,
        "play_suspension",
        "abusive_play",
        Some(7 * 86400),
    )
    .await;
    let suspended = |ends_at, reason| {
        Ok(Some(AccountRestriction {
            kind: RestrictionKind::PlaySuspension,
            ends_at,
            reason,
        }))
    };
    let restriction = gate.play_restriction(player).await;
    let expected = ends_in(&pool, 7 * 86400).await;
    let Ok(Some(found)) = restriction else {
        panic!("suspended")
    };
    assert!((expected - 1..=expected).contains(&found.ends_at.unwrap()));
    assert_eq!(found.reason, RestrictionReason::AbusivePlay);
    let permanent = measure(&pool, player, "play_suspension", "cheating_suspected", None).await;
    assert_eq!(
        gate.play_restriction(player).await,
        suspended(None, RestrictionReason::CheatingSuspected)
    );
    // Lifting applies from the next question.
    for id in [permanent, week] {
        sqlx::query("UPDATE account_sanctions SET lifted_at=now(),lifted_by_operator=gen_random_uuid(),lift_reason_code='early_release' WHERE id=$1")
            .bind(id)
            .execute(&pool)
            .await
            .unwrap();
    }
    let Ok(Some(found)) = gate.play_restriction(player).await else {
        panic!("still suspended for an hour")
    };
    assert_eq!(found.reason, RestrictionReason::OffensiveRoomName);
    // Other accounts are never affected.
    assert_eq!(gate.play_restriction(account(&pool).await).await, Ok(None));
    close_auth_pool(pool).await;
}
