//! Commands applied in PostgreSQL through the serving role. The target, its change and the
//! receipt are one transaction, so a key never acts twice.
use super::commands::{
    Accepted, CommandFuture, CommandStore, DailyState, MemoryEffect, NoticeState, ReportStatus,
    SanctionKind, SanctionState, StoreRefusal, Stored, VoidTarget, WindowState, invalidate_result,
    lift_result, maintenance_close_result, notice_withdraw_result, publish_result, reset_result,
    resolve_result, restore_result, sanction_result, schedule_result, switch_result, void_result,
};
use liar_ops_protocol::{
    commands::{CommandReceipt, CommandResult, OpsCommand, ReportResolution},
    service::NoticeText,
};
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

/// The two-key advisory lock space is apart from the one-key locks used elsewhere.
const MEMORY_COMMANDS: i32 = 307_001;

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
            let attempt = self.apply_once(&accepted);
            self.settle(attempt, &accepted).await
        })
    }

    fn apply_in_memory(
        &self,
        accepted: Accepted,
        effect: MemoryEffect,
    ) -> CommandFuture<'_, Result<Stored, StoreRefusal>> {
        Box::pin(async move {
            let attempt = self.record_once(&accepted, effect);
            self.settle(attempt, &accepted).await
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
    /// Bounds an attempt in time and answers a lost race over the key as a retry would be.
    async fn settle(
        &self,
        attempt: impl Future<Output = Result<Stored, Failure>>,
        accepted: &Accepted,
    ) -> Result<Stored, StoreRefusal> {
        let work = async {
            match attempt.await {
                Ok(stored) => Ok(stored),
                Err(Failure::Refused(refusal)) => Err(refusal),
                Err(Failure::Raced) => {
                    // The other attempt committed first: answer as for a retry.
                    let saved = saved(&self.pool, accepted.request.command_key)
                        .await
                        .map_err(|_| StoreRefusal::Unavailable)?
                        .ok_or(StoreRefusal::Unavailable)?;
                    replay(saved, accepted)
                }
            }
        };
        tokio::time::timeout(COMMAND_LIMIT, work)
            .await
            .unwrap_or(Err(StoreRefusal::Unavailable))
    }

    /// The effect runs between looking the key up and recording it, so a key that has a
    /// receipt never acts again; attempts on one key wait for each other, so it acts once.
    async fn record_once(
        &self,
        accepted: &Accepted,
        effect: MemoryEffect,
    ) -> Result<Stored, Failure> {
        let mut tx = self.pool.begin().await?;
        let key = accepted.request.command_key.as_bytes();
        sqlx::query("SELECT pg_advisory_xact_lock($1, $2)")
            .bind(MEMORY_COMMANDS)
            .bind(i32::from_be_bytes([key[0], key[1], key[2], key[3]]))
            .execute(&mut *tx)
            .await?;
        if let Some(saved) = saved(&mut *tx, accepted.request.command_key).await? {
            return replay(saved, accepted).map_err(Failure::Refused);
        }
        let mut result = effect().await.map_err(Failure::Refused)?;
        // A match no longer in memory may have ended and been stored.
        if let (OpsCommand::MatchVoid { match_id, .. }, CommandResult::NotFound) =
            (&accepted.request.command, result)
        {
            let stored: Option<String> =
                sqlx::query_scalar("SELECT reason FROM online_match_results WHERE id=$1")
                    .bind(match_id)
                    .fetch_optional(&mut *tx)
                    .await?;
            result = void_result(match stored {
                Some(reason) => VoidTarget::Ended {
                    by_operator: reason == "operator_void",
                },
                None => VoidTarget::Missing,
            });
        }
        let reference = (result != CommandResult::NotFound)
            .then(|| accepted.request.command.target())
            .flatten();
        let stored = record(&mut tx, accepted, result, reference).await?;
        tx.commit().await?;
        Ok(stored)
    }

    async fn apply_once(&self, accepted: &Accepted) -> Result<Stored, Failure> {
        let request = &accepted.request;
        let mut tx = self.pool.begin().await?;
        if let Some(saved) = saved(&mut *tx, request.command_key).await? {
            return replay(saved, accepted).map_err(Failure::Refused);
        }
        let operator = request.actor.operator_id;
        let key = request.command_key;
        let (result, reference) = match request.command.clone() {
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
            OpsCommand::NoticePublish {
                notice_id,
                notice_kind,
                starts_at,
                ends_at,
                texts,
                reason,
            } => {
                serialize_notices(&mut tx).await?;
                let (timely, active, taken): (bool, i64, bool) = sqlx::query_as(
                    "SELECT s >= now() - interval '60 seconds' AND s <= now() + interval '30 days'
                              AND e > now() AND e > s AND e - s <= interval '30 days',
                            (SELECT count(*) FROM service_notices
                               WHERE withdrawn_at IS NULL AND ends_at > now()),
                            EXISTS(SELECT 1 FROM service_notices WHERE id=$1)
                              OR EXISTS(SELECT 1 FROM maintenance_windows WHERE id=$1)
                     FROM (SELECT coalesce(to_timestamp($2::bigint::float8), now()) AS s,
                                  to_timestamp($3::bigint::float8) AS e) t",
                )
                .bind(notice_id)
                .bind(starts_at)
                .bind(ends_at)
                .fetch_one(&mut *tx)
                .await?;
                let result = publish_result(timely, active, taken);
                if result == CommandResult::Applied {
                    let notice = Notice {
                        id: notice_id,
                        kind: notice_kind.as_str(),
                        starts_at,
                        ends_at,
                        reason: reason.as_str(),
                    };
                    insert_notice(&mut tx, &notice, &texts, operator, key).await?;
                }
                (
                    result,
                    (result == CommandResult::Applied).then_some(notice_id),
                )
            }
            OpsCommand::NoticeWithdraw { notice_id, reason } => {
                let row: Option<(String, bool)> = sqlx::query_as(
                    "SELECT kind, withdrawn_at IS NULL AND ends_at > now()
                     FROM service_notices WHERE id=$1 FOR UPDATE",
                )
                .bind(notice_id)
                .fetch_optional(&mut *tx)
                .await?;
                let target = row.map(|(kind, showing)| match (kind.as_str(), showing) {
                    (_, false) => NoticeState::Closed,
                    ("maintenance", true) => NoticeState::Maintenance,
                    _ => NoticeState::Showing,
                });
                let result = notice_withdraw_result(target);
                if result == CommandResult::Applied {
                    withdraw_notice(&mut tx, notice_id, operator, reason.as_str()).await?;
                }
                (result, target.map(|_| notice_id))
            }
            OpsCommand::MaintenanceSchedule {
                window_id,
                starts_at,
                ends_at,
                texts,
                reason,
            } => {
                serialize_notices(&mut tx).await?;
                let (timely, overlaps, active, taken): (bool, bool, i64, bool) = sqlx::query_as(
                    "SELECT s >= now() - interval '60 seconds' AND s <= now() + interval '30 days',
                            EXISTS(SELECT 1 FROM maintenance_windows
                               WHERE cancelled_at IS NULL AND ends_at > now()
                                 AND starts_at < e AND ends_at > s),
                            (SELECT count(*) FROM service_notices
                               WHERE withdrawn_at IS NULL AND ends_at > now()),
                            EXISTS(SELECT 1 FROM service_notices WHERE id=$1)
                              OR EXISTS(SELECT 1 FROM maintenance_windows WHERE id=$1)
                     FROM (SELECT to_timestamp($2::bigint::float8) AS s,
                                  to_timestamp($3::bigint::float8) AS e) t",
                )
                .bind(window_id)
                .bind(starts_at)
                .bind(ends_at)
                .fetch_one(&mut *tx)
                .await?;
                let result = schedule_result(timely, overlaps, active, taken);
                if result == CommandResult::Applied {
                    // The notice warns from now until the window ends, under the same id.
                    let notice = Notice {
                        id: window_id,
                        kind: "maintenance",
                        starts_at: None,
                        ends_at,
                        reason: reason.as_str(),
                    };
                    insert_notice(&mut tx, &notice, &texts, operator, key).await?;
                    sqlx::query(
                        "INSERT INTO maintenance_windows
                           (id, notice_id, starts_at, ends_at, reason_code, created_by_operator, command_key)
                         VALUES ($1, $1, to_timestamp($2::bigint::float8), to_timestamp($3::bigint::float8),
                                 $4, $5, $6)",
                    )
                    .bind(window_id)
                    .bind(starts_at)
                    .bind(ends_at)
                    .bind(reason.as_str())
                    .bind(operator)
                    .bind(key)
                    .execute(&mut *tx)
                    .await?;
                }
                (
                    result,
                    (result == CommandResult::Applied).then_some(window_id),
                )
            }
            OpsCommand::MaintenanceCancel { window_id, reason }
            | OpsCommand::MaintenanceEndNow { window_id, reason } => {
                let end_now = matches!(request.command, OpsCommand::MaintenanceEndNow { .. });
                let state: Option<String> = sqlx::query_scalar(
                    "SELECT CASE WHEN cancelled_at IS NOT NULL OR ends_at <= now() THEN 'closed'
                                 WHEN now() <= starts_at THEN 'scheduled' ELSE 'paused' END
                     FROM maintenance_windows WHERE id=$1 FOR UPDATE",
                )
                .bind(window_id)
                .fetch_optional(&mut *tx)
                .await?;
                let target = state.map(|state| match state.as_str() {
                    "scheduled" => WindowState::Scheduled,
                    "paused" => WindowState::Paused,
                    _ => WindowState::Closed,
                });
                let result = maintenance_close_result(target, end_now);
                if result == CommandResult::Applied {
                    let reason = reason.as_str();
                    if end_now {
                        sqlx::query(
                            "UPDATE maintenance_windows
                             SET ends_at=now(), ended_early_at=now(), closed_by_operator=$2,
                                 close_reason_code=$3
                             WHERE id=$1",
                        )
                        .bind(window_id)
                        .bind(operator)
                        .bind(reason)
                        .execute(&mut *tx)
                        .await?;
                        sqlx::query(
                            "UPDATE service_notices SET ends_at=now()
                             WHERE id=(SELECT notice_id FROM maintenance_windows WHERE id=$1)
                               AND ends_at > now()",
                        )
                        .bind(window_id)
                        .execute(&mut *tx)
                        .await?;
                    } else {
                        sqlx::query(
                            "UPDATE maintenance_windows
                             SET cancelled_at=now(), closed_by_operator=$2, close_reason_code=$3
                             WHERE id=$1",
                        )
                        .bind(window_id)
                        .bind(operator)
                        .bind(reason)
                        .execute(&mut *tx)
                        .await?;
                        let notice: Uuid = sqlx::query_scalar(
                            "SELECT notice_id FROM maintenance_windows WHERE id=$1",
                        )
                        .bind(window_id)
                        .fetch_one(&mut *tx)
                        .await?;
                        withdraw_notice(&mut tx, notice, operator, reason).await?;
                    }
                }
                (result, target.map(|_| window_id))
            }
            OpsCommand::ReportResolve {
                report_id,
                resolution,
            } => {
                let row: Option<(String, Option<Uuid>, Uuid)> = sqlx::query_as(
                    "SELECT status, sanction_id, target_account_id
                     FROM player_reports WHERE id=$1 FOR UPDATE",
                )
                .bind(report_id)
                .fetch_optional(&mut *tx)
                .await?;
                let target = row
                    .as_ref()
                    .map(|(status, sanction, _)| {
                        let status = match status.as_str() {
                            "open" => ReportStatus::Open,
                            "dismissed" => ReportStatus::Dismissed,
                            "actioned" => ReportStatus::Actioned,
                            _ => return Err(Failure::Refused(StoreRefusal::Unavailable)),
                        };
                        Ok((status, *sanction))
                    })
                    .transpose()?;
                let (status, sanction) = match resolution {
                    ReportResolution::Dismissed { .. } => ("dismissed", None),
                    ReportResolution::Actioned { sanction_id, .. } => ("actioned", sanction_id),
                };
                // The measure is locked like the report, so it cannot go before the link is made.
                let fits = match (sanction, &row) {
                    (Some(sanction), Some((_, _, reported))) => sqlx::query_scalar::<_, bool>(
                        "SELECT account_id=$2 FROM account_sanctions WHERE id=$1 FOR KEY SHARE",
                    )
                    .bind(sanction)
                    .bind(reported)
                    .fetch_optional(&mut *tx)
                    .await?
                    .unwrap_or(false),
                    _ => true,
                };
                let result = resolve_result(target, &resolution, fits);
                if result == CommandResult::Applied {
                    sqlx::query(
                        "UPDATE player_reports
                         SET status=$2, resolved_at=now(), resolved_by_operator=$3,
                             sanction_id=$4, resolution_reason=$5
                         WHERE id=$1",
                    )
                    .bind(report_id)
                    .bind(status)
                    .bind(operator)
                    .bind(sanction)
                    .bind(resolution.reason())
                    .execute(&mut *tx)
                    .await?;
                }
                (result, target.map(|_| report_id))
            }
            // Their effect is in memory: `apply_in_memory` takes them.
            OpsCommand::RoomClose { .. }
            | OpsCommand::RoomResetName { .. }
            | OpsCommand::MatchVoid { .. } => {
                return Err(Failure::Refused(StoreRefusal::Unavailable));
            }
            OpsCommand::SwitchSet {
                key: switch,
                enabled,
                revision,
                reason,
            } => {
                let current: Option<(bool, i64)> = sqlx::query_as(
                    "SELECT enabled, revision FROM service_switches WHERE key=$1 FOR UPDATE",
                )
                .bind(switch.as_str())
                .fetch_optional(&mut *tx)
                .await?;
                let result = switch_result(current, enabled, revision);
                if result == CommandResult::Applied {
                    sqlx::query(
                        "UPDATE service_switches
                         SET enabled=$2, revision=revision+1, reason_code=$3,
                             updated_by_operator=$4, updated_at=now()
                         WHERE key=$1",
                    )
                    .bind(switch.as_str())
                    .bind(enabled)
                    .bind(reason.as_str())
                    .bind(operator)
                    .execute(&mut *tx)
                    .await?;
                }
                (result, None)
            }
        };
        let stored = record(&mut tx, accepted, result, reference).await?;
        tx.commit().await?;
        Ok(stored)
    }
}

/// Writes the receipt in the transaction that made its effect.
async fn record(
    tx: &mut PgConnection,
    accepted: &Accepted,
    result: CommandResult,
    reference: Option<Uuid>,
) -> Result<Stored, sqlx::Error> {
    let request = &accepted.request;
    let accepted_at: i64 = sqlx::query_scalar(
        "INSERT INTO ops_command_receipts
           (command_key, command_kind, request_digest, operator_id, result_code, result_ref)
         VALUES ($1, $2, $3, $4, $5, $6)
         RETURNING floor(EXTRACT(EPOCH FROM accepted_at))::bigint",
    )
    .bind(request.command_key)
    .bind(request.command.kind())
    .bind(accepted.digest.as_slice())
    .bind(request.actor.operator_id)
    .bind(result.as_str())
    .bind(reference)
    .fetch_one(tx)
    .await?;
    Ok(Stored {
        receipt: CommandReceipt {
            command_key: request.command_key,
            kind: request.command.kind().into(),
            result,
            result_ref: reference,
            accepted_at,
        },
        fresh: true,
    })
}

/// One lock for every notice and window change, so two at once cannot both pass the limit or
/// take the same hours.
async fn serialize_notices(tx: &mut PgConnection) -> Result<(), sqlx::Error> {
    sqlx::query("SELECT pg_advisory_xact_lock(298001)")
        .execute(tx)
        .await
        .map(|_| ())
}

struct Notice<'a> {
    id: Uuid,
    kind: &'a str,
    /// None starts it at the transaction's time.
    starts_at: Option<i64>,
    ends_at: i64,
    reason: &'a str,
}

async fn insert_notice(
    tx: &mut PgConnection,
    notice: &Notice<'_>,
    texts: &[NoticeText],
    operator: Uuid,
    key: Uuid,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO service_notices
           (id, kind, starts_at, ends_at, reason_code, created_by_operator, command_key)
         VALUES ($1, $2, coalesce(to_timestamp($3::bigint::float8), now()),
                 to_timestamp($4::bigint::float8), $5, $6, $7)",
    )
    .bind(notice.id)
    .bind(notice.kind)
    .bind(notice.starts_at)
    .bind(notice.ends_at)
    .bind(notice.reason)
    .bind(operator)
    .bind(key)
    .execute(&mut *tx)
    .await?;
    let column = |pick: fn(&NoticeText) -> &str| -> Vec<&str> { texts.iter().map(pick).collect() };
    sqlx::query(
        "INSERT INTO service_notice_texts (notice_id, locale, title, body)
         SELECT $1, locale, title, body FROM unnest($2::text[], $3::text[], $4::text[])
           AS t(locale, title, body)",
    )
    .bind(notice.id)
    .bind(column(|text| &text.locale))
    .bind(column(|text| &text.title))
    .bind(column(|text| &text.body))
    .execute(tx)
    .await
    .map(|_| ())
}

async fn withdraw_notice(
    tx: &mut PgConnection,
    notice: Uuid,
    operator: Uuid,
    reason: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE service_notices
         SET withdrawn_at=now(), withdrawn_by_operator=$2, withdraw_reason_code=$3
         WHERE id=$1 AND withdrawn_at IS NULL",
    )
    .bind(notice)
    .bind(operator)
    .bind(reason)
    .execute(tx)
    .await
    .map(|_| ())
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
