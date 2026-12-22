use super::*;
use liar_ops_protocol::{
    Role,
    commands::{
        ActionReason, CommandRequest, CommandResult, OpsActor, OpsCommand, ReversalReason,
        SanctionDuration,
    },
};
use liar_server::events::EventRetentionStore;
use liar_server::operations::*;
use sqlx::{AssertSqlSafe, Connection, PgConnection, PgPool};

const MODERATOR: Uuid = Uuid::from_u128(0x1111_2222_3333_4444_8555_6666_7777_8888);
const OWNER: Uuid = Uuid::from_u128(0x9999_2222_3333_4444_8555_6666_7777_8888);

/// A throwaway database migrated and granted as production is, used through `liar_app`.
struct Fresh {
    name: String,
    root: PgPool,
    serving: PgPool,
}
impl Fresh {
    async fn create() -> Self {
        let server = env::var("DATABASE_URL").expect("DATABASE_URL is required");
        let name = format!("ops285_{}", Uuid::new_v4().simple());
        let mut connection = PgConnection::connect(&server).await.unwrap();
        for statement in [
            "DO $$BEGIN CREATE ROLE liar_app NOLOGIN; EXCEPTION WHEN duplicate_object OR unique_violation THEN NULL; END$$".to_owned(),
            format!("CREATE DATABASE {name}"),
        ] {
            sqlx::raw_sql(AssertSqlSafe(statement))
                .execute(&mut connection)
                .await
                .unwrap();
        }
        connection.close().await.unwrap();
        let (base, _) = server.rsplit_once('/').unwrap();
        let url = format!("{base}/{name}");
        let root = PgPoolOptions::new()
            .max_connections(2)
            .connect(&url)
            .await
            .unwrap();
        let repository = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        Migrator::new(repository.join("migrations"))
            .await
            .unwrap()
            .run(&root)
            .await
            .unwrap();
        let grants = std::fs::read_to_string(repository.join("deploy/serving-grants.sql")).unwrap();
        sqlx::raw_sql(AssertSqlSafe(grants))
            .execute(&root)
            .await
            .unwrap();
        let serving = PgPoolOptions::new()
            .max_connections(4)
            .after_connect(|connection, _| {
                Box::pin(async move {
                    sqlx::query("SET ROLE liar_app").execute(connection).await?;
                    Ok(())
                })
            })
            .connect(&url)
            .await
            .unwrap();
        Self {
            name,
            root,
            serving,
        }
    }
    async fn drop(self) {
        self.serving.close().await;
        self.root.close().await;
        let server = env::var("DATABASE_URL").unwrap();
        let mut connection = PgConnection::connect(&server).await.unwrap();
        sqlx::raw_sql(AssertSqlSafe(format!(
            "DROP DATABASE {} WITH (FORCE)",
            self.name
        )))
        .execute(&mut connection)
        .await
        .unwrap();
    }
    async fn account(&self, nickname: Option<&str>) -> Uuid {
        let id = Uuid::new_v4();
        sqlx::query("INSERT INTO auth_accounts(id,nickname,created_at,last_seen_at) VALUES($1,$2,now(),now())")
            .bind(id)
            .bind(nickname)
            .execute(&self.root)
            .await
            .unwrap();
        id
    }
    async fn completion(&self, account: Uuid) -> Uuid {
        let daily: String = sqlx::query_scalar("INSERT INTO daily_definitions SELECT to_char(d,'YYYY-MM-DD')||':v1:'||repeat('b',64),d,1,'{}',d::timestamp AT TIME ZONE 'UTC',(d::timestamp AT TIME ZONE 'UTC')+interval '604800 seconds' FROM (SELECT (now() AT TIME ZONE 'UTC')::date AS d) x RETURNING id")
            .fetch_one(&self.root)
            .await
            .unwrap();
        sqlx::query_scalar("INSERT INTO daily_completions(id,account_id,daily_id,attempt_id,replay_digest,opened_safe,mistakes,replayed_elapsed_ms,completed_at,replay_json,replay_expires_at,record_expires_at,verified_elapsed_ms) SELECT gen_random_uuid(),$1,$2,gen_random_uuid(),decode(repeat('d16e57d1',8),'hex'),200,0,5000,t,NULL,t+interval '604800 seconds',t+interval '7776000 seconds',5000 FROM (SELECT date_trunc('second',now()) AS t) x RETURNING id")
            .bind(account)
            .bind(daily)
            .fetch_one(&self.root)
            .await
            .unwrap()
    }
}

fn request(key: Uuid, operator: Uuid, role: Role, command: OpsCommand) -> Accepted {
    let request = CommandRequest {
        command_key: key,
        actor: OpsActor {
            operator_id: operator,
            role,
        },
        command,
    };
    Accepted {
        request,
        digest: command_digest(&request),
    }
}

fn moderator(command: OpsCommand) -> Accepted {
    request(Uuid::new_v4(), MODERATOR, Role::Moderator, command)
}

fn owner(command: OpsCommand) -> Accepted {
    request(Uuid::new_v4(), OWNER, Role::Owner, command)
}

fn suspend(account_id: Uuid, duration: SanctionDuration) -> OpsCommand {
    OpsCommand::AccountSuspend {
        account_id,
        duration,
        reason: ActionReason::AbusivePlay,
    }
}

fn lift(sanction_id: Uuid) -> OpsCommand {
    OpsCommand::SanctionLift {
        sanction_id,
        reason: ReversalReason::AppealAccepted,
    }
}

async fn applied(store: &PgCommands, accepted: Accepted) -> (CommandResult, Option<Uuid>) {
    let stored = store.apply(accepted).await.unwrap();
    assert!(stored.fresh);
    assert_eq!(stored.receipt.command_key, accepted.request.command_key);
    assert_eq!(stored.receipt.kind, accepted.request.command.kind());
    (stored.receipt.result, stored.receipt.result_ref)
}

#[tokio::test]
#[ignore = "requires real PostgreSQL; executed in database CI"]
async fn measures_on_accounts_are_kept_lifted_and_answered_once_per_key() {
    let db = Fresh::create().await;
    let store = PgCommands::new(db.serving.clone());
    let player = db.account(Some("Rude Name")).await;

    let first = moderator(suspend(player, SanctionDuration::Days7));
    let (result, suspension) = applied(&store, first).await;
    assert_eq!(result, CommandResult::Applied);
    let suspension = suspension.unwrap();
    let row: (Uuid, String, String, bool, Uuid, Uuid) = sqlx::query_as(
        "SELECT account_id,kind,reason_code,ends_at-starts_at=interval '7 days',issued_by_operator,command_key FROM account_sanctions WHERE id=$1",
    )
    .bind(suspension)
    .fetch_one(&db.root)
    .await
    .unwrap();
    assert_eq!(
        row,
        (
            player,
            "play_suspension".into(),
            "abusive_play".into(),
            true,
            MODERATOR,
            first.request.command_key
        )
    );

    // A retry gets the first answer; the same key for something else is refused.
    let again = store.apply(first).await.unwrap();
    assert!(!again.fresh);
    assert_eq!(again.receipt.result_ref, Some(suspension));
    let mut reused = request(
        first.request.command_key,
        MODERATOR,
        Role::Moderator,
        suspend(player, SanctionDuration::Days3),
    );
    assert_eq!(store.apply(reused).await, Err(StoreRefusal::KeyReused));
    reused = request(
        first.request.command_key,
        OWNER,
        Role::Owner,
        suspend(player, SanctionDuration::Days7),
    );
    assert_eq!(store.apply(reused).await, Err(StoreRefusal::KeyReused));
    assert_eq!(
        store.receipt(first.request.command_key).await.unwrap(),
        Some(again.receipt.clone())
    );
    assert_eq!(store.receipt(Uuid::new_v4()).await.unwrap(), None);

    // Measures add up and each is lifted on its own.
    let (_, exclusion) = applied(
        &store,
        owner(OpsCommand::AccountExcludeRanking {
            account_id: player,
            duration: SanctionDuration::Permanent,
            reason: ActionReason::CheatingSuspected,
        }),
    )
    .await;
    let exclusion = exclusion.unwrap();
    let ends: Option<i64> = sqlx::query_scalar(
        "SELECT floor(EXTRACT(EPOCH FROM ends_at))::bigint FROM account_sanctions WHERE id=$1",
    )
    .bind(exclusion)
    .fetch_one(&db.root)
    .await
    .unwrap();
    assert_eq!(ends, None);
    assert_eq!(
        applied(&store, moderator(lift(suspension))).await,
        (CommandResult::Applied, Some(suspension))
    );
    let lifted: (bool, Option<Uuid>, Option<String>) = sqlx::query_as(
        "SELECT lifted_at IS NOT NULL,lifted_by_operator,lift_reason_code FROM account_sanctions WHERE id=$1",
    )
    .bind(suspension)
    .fetch_one(&db.root)
    .await
    .unwrap();
    assert_eq!(
        lifted,
        (true, Some(MODERATOR), Some("appeal_accepted".into()))
    );
    assert_eq!(
        applied(&store, moderator(lift(suspension))).await,
        (CommandResult::Unchanged, Some(suspension))
    );

    // Only an owner lifts a permanent measure; a refused command leaves no receipt.
    let refused = moderator(lift(exclusion));
    assert_eq!(store.apply(refused).await, Err(StoreRefusal::Forbidden));
    assert_eq!(
        store.receipt(refused.request.command_key).await.unwrap(),
        None
    );
    assert_eq!(
        applied(&store, owner(lift(exclusion))).await,
        (CommandResult::Applied, Some(exclusion))
    );

    // A measure that ran out is already over.
    let (_, short) = applied(&store, moderator(suspend(player, SanctionDuration::Days1))).await;
    sqlx::query("UPDATE account_sanctions SET starts_at=starts_at-interval '2 days',issued_at=issued_at-interval '2 days',ends_at=ends_at-interval '2 days' WHERE id=$1")
        .bind(short.unwrap())
        .execute(&db.root)
        .await
        .unwrap();
    assert_eq!(
        applied(&store, moderator(lift(short.unwrap()))).await,
        (CommandResult::Unchanged, short)
    );

    // The nickname goes, and a second reset finds nothing to do.
    let reset = |account_id| OpsCommand::AccountResetNickname {
        account_id,
        reason: ActionReason::OffensiveNickname,
    };
    let (result, record) = applied(&store, moderator(reset(player))).await;
    assert_eq!(result, CommandResult::Applied);
    let nickname: Option<String> =
        sqlx::query_scalar("SELECT nickname FROM auth_accounts WHERE id=$1")
            .bind(player)
            .fetch_one(&db.root)
            .await
            .unwrap();
    assert_eq!(nickname, None);
    let history: (String, bool) =
        sqlx::query_as("SELECT kind,ends_at=starts_at FROM account_sanctions WHERE id=$1")
            .bind(record.unwrap())
            .fetch_one(&db.root)
            .await
            .unwrap();
    assert_eq!(history, ("nickname_reset".into(), true));
    assert_eq!(
        applied(&store, moderator(reset(player))).await,
        (CommandResult::Unchanged, None)
    );
    assert_eq!(
        applied(&store, owner(lift(record.unwrap()))).await,
        (CommandResult::Unchanged, record)
    );

    // Unknown targets are answered too, and the answer is kept.
    for command in [
        suspend(Uuid::new_v4(), SanctionDuration::Days1),
        reset(Uuid::new_v4()),
        lift(Uuid::new_v4()),
    ] {
        let missing = moderator(command);
        assert_eq!(
            applied(&store, missing).await,
            (CommandResult::NotFound, None)
        );
        assert_eq!(
            store
                .receipt(missing.request.command_key)
                .await
                .unwrap()
                .map(|receipt| receipt.result),
            Some(CommandResult::NotFound)
        );
    }
    let receipts: Vec<(String, Uuid, i32)> = sqlx::query_as(
        "SELECT result_code,operator_id,octet_length(request_digest) FROM ops_command_receipts ORDER BY accepted_at",
    )
    .fetch_all(&db.root)
    .await
    .unwrap();
    assert_eq!(receipts.len(), 13);
    assert!(receipts.iter().all(|(_, _, digest)| *digest == 32));
    db.drop().await;
}

#[tokio::test]
#[ignore = "requires real PostgreSQL; executed in database CI"]
async fn daily_records_are_invalidated_and_restored_in_turn() {
    let db = Fresh::create().await;
    let store = PgCommands::new(db.serving.clone());
    let player = db.account(Some("Player")).await;
    let completion = db.completion(player).await;
    let invalidate = OpsCommand::DailyInvalidate {
        completion_id: completion,
        reason: ActionReason::CheatingSuspected,
    };
    let restore = OpsCommand::DailyRestore {
        completion_id: completion,
        reason: ReversalReason::IssuedInError,
    };
    for (command, expected) in [
        (restore, CommandResult::Unchanged),
        (invalidate, CommandResult::Applied),
        (invalidate, CommandResult::Unchanged),
        (restore, CommandResult::Applied),
        (restore, CommandResult::Unchanged),
        (invalidate, CommandResult::Applied),
    ] {
        assert_eq!(
            applied(&store, moderator(command)).await,
            (expected, Some(completion)),
            "{}",
            command.kind()
        );
    }
    let row: (String, Uuid, Option<String>) = sqlx::query_as(
        "SELECT reason_code,invalidated_by_operator,restore_reason_code FROM daily_completion_invalidations WHERE completion_id=$1",
    )
    .bind(completion)
    .fetch_one(&db.root)
    .await
    .unwrap();
    assert_eq!(row, ("cheating_suspected".into(), MODERATOR, None));
    for command in [
        OpsCommand::DailyInvalidate {
            completion_id: Uuid::new_v4(),
            reason: ActionReason::CheatingSuspected,
        },
        OpsCommand::DailyRestore {
            completion_id: Uuid::new_v4(),
            reason: ReversalReason::IssuedInError,
        },
    ] {
        assert_eq!(
            applied(&store, moderator(command)).await,
            (CommandResult::NotFound, None)
        );
    }
    // The invalidation goes with the record it belongs to.
    sqlx::query("DELETE FROM daily_completions WHERE id=$1")
        .bind(completion)
        .execute(&db.root)
        .await
        .unwrap();
    let left: i64 = sqlx::query_scalar("SELECT count(*) FROM daily_completion_invalidations")
        .fetch_one(&db.root)
        .await
        .unwrap();
    assert_eq!(left, 0);
    db.drop().await;
}

#[tokio::test]
#[ignore = "requires real PostgreSQL; executed in database CI"]
async fn the_same_key_sent_twice_at_once_acts_once() {
    let db = Fresh::create().await;
    let store = Arc::new(PgCommands::new(db.serving.clone()));
    let player = db.account(Some("Player")).await;
    for _ in 0..4 {
        let accepted = moderator(suspend(player, SanctionDuration::Days3));
        let runs: Vec<_> = (0..3)
            .map(|_| {
                let store = store.clone();
                tokio::spawn(async move { store.apply(accepted).await })
            })
            .collect();
        let mut fresh = 0;
        let mut receipts = Vec::new();
        for run in runs {
            let stored = run.await.unwrap().unwrap();
            fresh += usize::from(stored.fresh);
            receipts.push(stored.receipt);
        }
        assert_eq!(fresh, 1);
        assert!(receipts.windows(2).all(|pair| pair[0] == pair[1]));
    }
    let sanctions: i64 = sqlx::query_scalar("SELECT count(*) FROM account_sanctions")
        .fetch_one(&db.root)
        .await
        .unwrap();
    assert_eq!(sanctions, 4);
    db.drop().await;
}

#[tokio::test]
#[ignore = "requires real PostgreSQL; executed in database CI"]
async fn the_serving_role_cannot_rewrite_a_measure_or_a_receipt() {
    let db = Fresh::create().await;
    let store = PgCommands::new(db.serving.clone());
    let player = db.account(Some("Player")).await;
    applied(&store, moderator(suspend(player, SanctionDuration::Days7))).await;
    for statement in [
        "UPDATE account_sanctions SET reason_code='abusive_play'",
        "UPDATE account_sanctions SET ends_at=now()",
        "UPDATE account_sanctions SET issued_by_operator=gen_random_uuid()",
        "UPDATE ops_command_receipts SET result_code='applied'",
        "TRUNCATE account_sanctions",
        "TRUNCATE ops_command_receipts",
    ] {
        assert!(
            sqlx::query(statement).execute(&db.serving).await.is_err(),
            "{statement}"
        );
    }
    // The table keeps its own rules, whoever writes.
    for statement in [
        "INSERT INTO account_sanctions(account_id,kind,reason_code,starts_at,ends_at,issued_by_operator,issued_at,command_key) SELECT id,'ban','abusive_play',now(),now(),gen_random_uuid(),now(),gen_random_uuid() FROM auth_accounts",
        "INSERT INTO account_sanctions(account_id,kind,reason_code,starts_at,ends_at,issued_by_operator,issued_at,command_key) SELECT id,'play_suspension','said something rude',now(),now(),gen_random_uuid(),now(),gen_random_uuid() FROM auth_accounts",
        "INSERT INTO account_sanctions(account_id,kind,reason_code,starts_at,ends_at,issued_by_operator,issued_at,command_key) SELECT id,'nickname_reset','offensive_nickname',now(),NULL,gen_random_uuid(),now(),gen_random_uuid() FROM auth_accounts",
        "UPDATE account_sanctions SET lifted_at=now()",
        "INSERT INTO ops_command_receipts(command_key,command_kind,request_digest,operator_id,result_code) VALUES(gen_random_uuid(),'account_suspend','\\x00',gen_random_uuid(),'applied')",
    ] {
        assert!(
            sqlx::query(statement).execute(&db.serving).await.is_err(),
            "{statement}"
        );
    }
    db.drop().await;
}

#[tokio::test]
#[ignore = "requires real PostgreSQL; executed in database CI"]
async fn receipts_go_after_a_week_and_measures_a_year_after_they_end() {
    let db = Fresh::create().await;
    let store = PgCommands::new(db.serving.clone());
    let player = db.account(Some("Player")).await;
    let mut kept = Vec::new();
    let mut gone = Vec::new();
    // Ended long ago (lifted, ran out), ended recently, never ending, and still running.
    for (age, lift_it, duration) in [
        (400, true, SanctionDuration::Days30),
        (400, false, SanctionDuration::Days7),
        (300, true, SanctionDuration::Days30),
        (400, false, SanctionDuration::Permanent),
        (0, false, SanctionDuration::Days30),
    ] {
        let (_, id) = applied(&store, owner(suspend(player, duration))).await;
        let id = id.unwrap();
        if lift_it {
            applied(&store, owner(lift(id))).await;
        }
        sqlx::query("UPDATE account_sanctions SET starts_at=starts_at-$2*interval '1 day',issued_at=issued_at-$2*interval '1 day',ends_at=ends_at-$2*interval '1 day',lifted_at=lifted_at-$2*interval '1 day' WHERE id=$1")
            .bind(id)
            .bind(f64::from(age))
            .execute(&db.root)
            .await
            .unwrap();
        if age == 400 && duration != SanctionDuration::Permanent {
            gone.push(id);
        } else {
            kept.push(id);
        }
    }
    // Both receipts of the recently ended one: its suspension and its lift.
    sqlx::query("UPDATE ops_command_receipts SET accepted_at=accepted_at-interval '8 days' WHERE result_ref=$1")
        .bind(kept[0])
        .execute(&db.root)
        .await
        .unwrap();
    let retention = PgCommandRetention::new(db.serving.clone());
    let batch = retention.reap(Duration::from_secs(2)).await.unwrap();
    assert_eq!((batch.deleted, batch.has_more), (4, false));
    let left: Vec<Uuid> = sqlx::query_scalar("SELECT id FROM account_sanctions ORDER BY issued_at")
        .fetch_all(&db.root)
        .await
        .unwrap();
    assert!(gone.iter().all(|id| !left.contains(id)));
    assert!(kept.iter().all(|id| left.contains(id)));
    let old_receipts: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM ops_command_receipts WHERE accepted_at < now() - interval '7 days'",
    )
    .fetch_one(&db.root)
    .await
    .unwrap();
    assert_eq!(old_receipts, 0);
    let idle = retention.reap(Duration::from_secs(2)).await.unwrap();
    assert_eq!((idle.deleted, idle.has_more), (0, false));
    db.drop().await;
}
