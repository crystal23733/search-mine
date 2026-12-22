//! Commands applied in PostgreSQL through the serving role. The target, its change and the
//! receipt are one transaction, so a key never acts twice.
use super::commands::{
    Accepted, CommandFuture, CommandStore, DailyState, SanctionKind, SanctionState, StoreRefusal,
    Stored, invalidate_result, lift_result, reset_result, restore_result, sanction_result,
};
use liar_ops_protocol::commands::{CommandReceipt, CommandResult, OpsCommand};
use sqlx::{PgConnection, PgPool, Row, postgres::PgRow};
use std::time::Duration;
use uuid::Uuid;

/// Kept below the listener's own two seconds, so the listener always answers first.
const COMMAND_LIMIT: Duration = Duration::from_millis(1500);
const UNIQUE_VIOLATION: &str = "23505";

pub struct PgCommands {
    pool: PgPool,
}
impl PgCommands {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

enum Failure {
    Refused(StoreRefusal),
    /// The same key was being written at the same time.
    Raced,
}
impl From<sqlx::Error> for Failure {
    fn from(error: sqlx::Error) -> Self {
        match error {
            sqlx::Error::Database(error) if error.code().as_deref() == Some(UNIQUE_VIOLATION) => {
                Self::Raced
            }
            _ => Self::Refused(StoreRefusal::Unavailable),
        }
    }
}

impl CommandStore for PgCommands {
    fn apply(&self, accepted: Accepted) -> CommandFuture<'_, Result<Stored, StoreRefusal>> {
        Box::pin(async move {
            let work = async {
                match self.apply_once(&accepted).await {
                    Ok(stored) => Ok(stored),
                    Err(Failure::Refused(refusal)) => Err(refusal),
                    Err(Failure::Raced) => {
                        // The other attempt committed first: answer as for a retry.
                        let saved = saved(&self.pool, accepted.request.command_key)
                            .await
                            .map_err(|_| StoreRefusal::Unavailable)?
                            .ok_or(StoreRefusal::Unavailable)?;
                        replay(saved, &accepted)
                    }
                }
            };
            tokio::time::timeout(COMMAND_LIMIT, work)
                .await
                .unwrap_or(Err(StoreRefusal::Unavailable))
        })
    }

    fn receipt(
        &self,
        key: Uuid,
    ) -> CommandFuture<'_, Result<Option<CommandReceipt>, StoreRefusal>> {
        Box::pin(async move {
            let read = saved(&self.pool, key);
            match tokio::time::timeout(COMMAND_LIMIT, read).await {
                Ok(Ok(saved)) => Ok(saved.map(|saved| saved.receipt)),
                _ => Err(StoreRefusal::Unavailable),
            }
        })
    }
}

impl PgCommands {
    async fn apply_once(&self, accepted: &Accepted) -> Result<Stored, Failure> {
        let request = accepted.request;
        let mut tx = self.pool.begin().await?;
        if let Some(saved) = saved(&mut *tx, request.command_key).await? {
            return replay(saved, accepted).map_err(Failure::Refused);
        }
        let operator = request.actor.operator_id;
        let key = request.command_key;
        let (result, reference) = match request.command {
            OpsCommand::AccountResetNickname { account_id, reason } => {
                let has_nickname: Option<bool> = sqlx::query_scalar(
                    "SELECT nickname IS NOT NULL FROM auth_accounts WHERE id=$1 FOR UPDATE",
                )
                .bind(account_id)
                .fetch_optional(&mut *tx)
                .await?;
                let result = reset_result(has_nickname);
                let mut reference = None;
                if result == CommandResult::Applied {
                    sqlx::query("UPDATE auth_accounts SET nickname=NULL WHERE id=$1")
                        .bind(account_id)
                        .execute(&mut *tx)
                        .await?;
                    let id = insert_sanction(
                        &mut tx,
                        account_id,
                        SanctionKind::NicknameReset,
                        reason.as_str(),
                        Some(0),
                        operator,
                        key,
                    )
                    .await?;
                    reference = Some(id);
                }
                (result, reference)
            }
            OpsCommand::AccountSuspend {
                account_id,
                duration,
                reason,
            }
            | OpsCommand::AccountExcludeRanking {
                account_id,
                duration,
                reason,
            } => {
                let kind = if matches!(request.command, OpsCommand::AccountSuspend { .. }) {
                    SanctionKind::PlaySuspension
                } else {
                    SanctionKind::RankingExclusion
                };
                // The insert's foreign key keeps the account until the transaction ends.
                let exists: bool =
                    sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM auth_accounts WHERE id=$1)")
                        .bind(account_id)
                        .fetch_one(&mut *tx)
                        .await?;
                let result = sanction_result(exists);
                let mut reference = None;
                if result == CommandResult::Applied {
                    let id = insert_sanction(
                        &mut tx,
                        account_id,
                        kind,
                        reason.as_str(),
                        duration.days(),
                        operator,
                        key,
                    )
                    .await?;
                    reference = Some(id);
                }
                (result, reference)
            }
            OpsCommand::SanctionLift {
                sanction_id,
                reason,
            } => {
                let row = sqlx::query(
                    "SELECT kind, ends_at IS NULL AS permanent,
                            lifted_at IS NOT NULL OR coalesce(ends_at <= now(), false) AS ended
                     FROM account_sanctions WHERE id=$1 FOR UPDATE",
                )
                .bind(sanction_id)
                .fetch_optional(&mut *tx)
                .await?;
                let target = row.map(sanction_state).transpose()?;
                let result = lift_result(target, request.actor.role)
                    .map_err(|_| Failure::Refused(StoreRefusal::Forbidden))?;
                if result == CommandResult::Applied {
                    sqlx::query(
                        "UPDATE account_sanctions
                         SET lifted_at=now(), lifted_by_operator=$2, lift_reason_code=$3
                         WHERE id=$1",
                    )
                    .bind(sanction_id)
                    .bind(operator)
                    .bind(reason.as_str())
                    .execute(&mut *tx)
                    .await?;
                }
                (result, target.map(|_| sanction_id))
            }
            OpsCommand::DailyInvalidate {
                completion_id,
                reason,
            } => {
                let target = daily_state(&mut tx, completion_id).await?;
                let result = invalidate_result(target);
                if result == CommandResult::Applied {
                    // A restored record is invalidated again in the same row.
                    sqlx::query(
                        "INSERT INTO daily_completion_invalidations
                           (completion_id, reason_code, invalidated_at, invalidated_by_operator, command_key)
                         VALUES ($1, $2, now(), $3, $4)
                         ON CONFLICT (completion_id) DO UPDATE SET
                           reason_code=EXCLUDED.reason_code, invalidated_at=EXCLUDED.invalidated_at,
                           invalidated_by_operator=EXCLUDED.invalidated_by_operator,
                           restored_at=NULL, restored_by_operator=NULL, restore_reason_code=NULL,
                           command_key=EXCLUDED.command_key",
                    )
                    .bind(completion_id)
                    .bind(reason.as_str())
                    .bind(operator)
                    .bind(key)
                    .execute(&mut *tx)
                    .await?;
                }
                (result, target.map(|_| completion_id))
            }
            OpsCommand::DailyRestore {
                completion_id,
                reason,
            } => {
                let target = daily_state(&mut tx, completion_id).await?;
                let result = restore_result(target);
                if result == CommandResult::Applied {
                    sqlx::query(
                        "UPDATE daily_completion_invalidations
                         SET restored_at=now(), restored_by_operator=$2, restore_reason_code=$3
                         WHERE completion_id=$1",
                    )
                    .bind(completion_id)
                    .bind(operator)
                    .bind(reason.as_str())
                    .execute(&mut *tx)
                    .await?;
                }
                (result, target.map(|_| completion_id))
            }
        };
        let accepted_at: i64 = sqlx::query_scalar(
            "INSERT INTO ops_command_receipts
               (command_key, command_kind, request_digest, operator_id, result_code, result_ref)
             VALUES ($1, $2, $3, $4, $5, $6)
             RETURNING floor(EXTRACT(EPOCH FROM accepted_at))::bigint",
        )
        .bind(key)
        .bind(request.command.kind())
        .bind(accepted.digest.as_slice())
        .bind(operator)
        .bind(result.as_str())
        .bind(reference)
        .fetch_one(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(Stored {
            receipt: CommandReceipt {
                command_key: key,
                kind: request.command.kind().into(),
                result,
                result_ref: reference,
                accepted_at,
            },
            fresh: true,
        })
    }
}

/// `days` is None for a measure without an end, and zero for one that ends as it starts.
async fn insert_sanction(
    tx: &mut PgConnection,
    account: Uuid,
    kind: SanctionKind,
    reason: &str,
    days: Option<u32>,
    operator: Uuid,
    key: Uuid,
) -> Result<Uuid, sqlx::Error> {
    let days = days.map(|days| i32::try_from(days).unwrap_or(i32::MAX));
    sqlx::query_scalar(
        "INSERT INTO account_sanctions
           (account_id, kind, reason_code, starts_at, ends_at, issued_by_operator, issued_at, command_key)
         VALUES ($1, $2, $3, now(), now() + $4::int * interval '1 day', $5, now(), $6)
         RETURNING id",
    )
    .bind(account)
    .bind(kind.as_str())
    .bind(reason)
    .bind(days)
    .bind(operator)
    .bind(key)
    .fetch_one(tx)
    .await
}

fn sanction_state(row: PgRow) -> Result<SanctionState, Failure> {
    let kind: String = row.try_get("kind")?;
    Ok(SanctionState {
        kind: SanctionKind::parse(&kind).ok_or(Failure::Refused(StoreRefusal::Unavailable))?,
        permanent: row.try_get("permanent")?,
        ended: row.try_get("ended")?,
    })
}

async fn daily_state(
    tx: &mut PgConnection,
    completion: Uuid,
) -> Result<Option<DailyState>, sqlx::Error> {
    let invalidated: Option<bool> = sqlx::query_scalar(
        "SELECT i.completion_id IS NOT NULL AND i.restored_at IS NULL
         FROM daily_completions c
         LEFT JOIN daily_completion_invalidations i ON i.completion_id = c.id
         WHERE c.id=$1 FOR UPDATE OF c",
    )
    .bind(completion)
    .fetch_optional(tx)
    .await?;
    Ok(invalidated.map(|invalidated| {
        if invalidated {
            DailyState::Invalidated
        } else {
            DailyState::Counted
        }
    }))
}

struct Saved {
    receipt: CommandReceipt,
    digest: Vec<u8>,
}

async fn saved<'c, E>(executor: E, key: Uuid) -> Result<Option<Saved>, Failure>
where
    E: sqlx::PgExecutor<'c>,
{
    let row = sqlx::query(
        "SELECT command_kind, request_digest, result_code, result_ref,
                floor(EXTRACT(EPOCH FROM accepted_at))::bigint AS accepted_at
         FROM ops_command_receipts WHERE command_key=$1",
    )
    .bind(key)
    .fetch_optional(executor)
    .await?;
    let Some(row) = row else {
        return Ok(None);
    };
    let result: String = row.try_get("result_code")?;
    Ok(Some(Saved {
        receipt: CommandReceipt {
            command_key: key,
            kind: row.try_get("command_kind")?,
            result: CommandResult::parse(&result)
                .ok_or(Failure::Refused(StoreRefusal::Unavailable))?,
            result_ref: row.try_get("result_ref")?,
            accepted_at: row.try_get("accepted_at")?,
        },
        digest: row.try_get("request_digest")?,
    }))
}

fn replay(saved: Saved, accepted: &Accepted) -> Result<Stored, StoreRefusal> {
    if saved.digest != accepted.digest {
        return Err(StoreRefusal::KeyReused);
    }
    Ok(Stored {
        receipt: saved.receipt,
        fresh: false,
    })
}
