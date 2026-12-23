//! Keeps a report in one transaction: the reporter's row is locked first, so one person's
//! reports queue behind each other and the daily limit holds under concurrency. Times are the
//! database's, like the result retention they rely on.
use super::{DAILY_LIMIT, Filed, ReportStore, StoreFuture, StoreUnavailable, Submission};
use liar_protocol::sanctions::RestrictionReason;
use sqlx::{PgPool, Postgres, Row, Transaction};
use std::time::Duration;
use uuid::Uuid;

const STORE_LIMIT: Duration = Duration::from_secs(2);

pub struct PgReportStore {
    pool: PgPool,
}

impl PgReportStore {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

impl ReportStore for PgReportStore {
    fn file(&self, submission: Submission) -> StoreFuture<'_> {
        Box::pin(async move {
            tokio::time::timeout(STORE_LIMIT, file(&self.pool, submission))
                .await
                .unwrap_or(Err(StoreUnavailable))
        })
    }
}

/// The kept form: who, about whom, where, why, and the name shown if it is about a name.
struct Report {
    reporter: Uuid,
    target: Uuid,
    kind: &'static str,
    context: Uuid,
    reason: RestrictionReason,
    text: Option<String>,
}

async fn file(pool: &PgPool, submission: Submission) -> Result<Filed, StoreUnavailable> {
    let mut tx = pool.begin().await.map_err(unavailable)?;
    let reporter = match &submission {
        Submission::Match { reporter, .. } | Submission::Room { reporter, .. } => *reporter,
    };
    // Queues this reporter's reports and confirms the account is still there.
    let present: Option<i32> =
        sqlx::query_scalar("SELECT 1 FROM auth_accounts WHERE id=$1 FOR NO KEY UPDATE")
            .bind(reporter)
            .fetch_optional(&mut *tx)
            .await
            .map_err(unavailable)?;
    if present.is_none() {
        return Ok(Filed::NotFound);
    }
    let report = match submission {
        Submission::Match {
            reporter,
            match_id,
            seat,
            reason,
        } => match played(&mut tx, reporter, match_id, seat, reason).await? {
            Some(report) => report,
            None => return Ok(Filed::NotFound),
        },
        Submission::Room {
            reporter,
            room_id,
            target,
            reason,
            text,
        } => {
            if target == reporter {
                return Ok(Filed::NotFound);
            }
            Report {
                reporter,
                target,
                kind: "room",
                context: room_id,
                reason,
                text: Some(text),
            }
        }
    };
    let kept: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM player_reports WHERE reporter_account_id=$1
           AND target_account_id=$2 AND context_kind=$3 AND context_id=$4)",
    )
    .bind(report.reporter)
    .bind(report.target)
    .bind(report.kind)
    .bind(report.context)
    .fetch_one(&mut *tx)
    .await
    .map_err(unavailable)?;
    if kept {
        return Ok(Filed::Accepted);
    }
    let today: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM player_reports
         WHERE reporter_account_id=$1 AND created_at > now() - interval '24 hours'",
    )
    .bind(report.reporter)
    .fetch_one(&mut *tx)
    .await
    .map_err(unavailable)?;
    if today >= DAILY_LIMIT {
        return Ok(Filed::LimitReached);
    }
    let inserted = sqlx::query(
        "INSERT INTO player_reports(id,reporter_account_id,target_account_id,context_kind,
           context_id,reason_code,reported_text) VALUES($1,$2,$3,$4,$5,$6,$7)",
    )
    .bind(Uuid::new_v4())
    .bind(report.reporter)
    .bind(report.target)
    .bind(report.kind)
    .bind(report.context)
    .bind(report.reason.as_str())
    .bind(report.text)
    .execute(&mut *tx)
    .await;
    match inserted {
        // A room member seen a moment ago whose account has been deleted since.
        Err(sqlx::Error::Database(cause)) if cause.is_foreign_key_violation() => {
            return Ok(Filed::NotFound);
        }
        Err(cause) => return Err(unavailable(cause)),
        Ok(_) => {}
    }
    tx.commit().await.map_err(unavailable)?;
    Ok(Filed::Accepted)
}

/// The person at `seat` of a match the reporter also played, saved within the last day.
async fn played(
    tx: &mut Transaction<'_, Postgres>,
    reporter: Uuid,
    match_id: Uuid,
    seat: u8,
    reason: RestrictionReason,
) -> Result<Option<Report>, StoreUnavailable> {
    let row = sqlx::query(
        "SELECT them.account_id, result.room_id IS NOT NULL AS round, account.nickname
         FROM online_match_results result
         JOIN online_match_players them ON them.match_id=result.id AND them.seat=$2
         JOIN online_match_players us ON us.match_id=result.id AND us.account_id=$3
         JOIN auth_accounts account ON account.id=them.account_id
         WHERE result.id=$1 AND result.recorded_at > now() - interval '24 hours'
           AND them.account_id <> $3",
    )
    .bind(match_id)
    .bind(i16::from(seat))
    .bind(reporter)
    .fetch_optional(&mut **tx)
    .await
    .map_err(unavailable)?;
    let Some(row) = row else {
        return Ok(None);
    };
    let target: Uuid = row.try_get("account_id").map_err(unavailable)?;
    let round: bool = row.try_get("round").map_err(unavailable)?;
    let nickname: Option<String> = row.try_get("nickname").map_err(unavailable)?;
    let text = match reason {
        // Only a multiplayer round shows names, and only a name can be reported as one.
        RestrictionReason::OffensiveNickname => match nickname.filter(|_| round) {
            Some(name) => Some(name),
            None => return Ok(None),
        },
        RestrictionReason::OffensiveRoomName => return Ok(None),
        RestrictionReason::AbusivePlay | RestrictionReason::CheatingSuspected => None,
    };
    Ok(Some(Report {
        reporter,
        target,
        kind: "match",
        context: match_id,
        reason,
        text,
    }))
}

fn unavailable(_: sqlx::Error) -> StoreUnavailable {
    StoreUnavailable
}
