//! Reads the `ops_read` views with a role that has no access to any table. PostgreSQL builds
//! each row as the contract's JSON, so the selected columns are all that can leave it.
use super::db;
use crate::{
    domain::{
        AdminError, ReceiptWindow, ReportCounts, ReportCursor, ReportFilter, ReportRow,
        SanctionRow, SearchCursor, ServiceRows,
    },
    ports::{PortFuture, ReadModel},
};
use liar_admin_protocol::{
    AccountMatch, AccountSummary, ActionReason, DailyDay, DailyRecord, JobRunView, MatchDetail,
    MatchPlayer, RecentActivity, RecoveryState, ReturnMetric, WeeklyMetric,
};
use serde::{Deserialize, de::DeserializeOwned};
use sqlx::{PgPool, Postgres, postgres::PgArguments, query::QueryScalar, types::Json};
use uuid::Uuid;

pub struct PgReadModel {
    pool: PgPool,
}
impl PgReadModel {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
    pub async fn close(&self) {
        self.pool.close().await;
    }
    async fn many<T: DeserializeOwned + Send + Unpin + 'static>(
        &self,
        query: QueryScalar<'_, Postgres, Json<T>, PgArguments>,
    ) -> Result<Vec<T>, AdminError> {
        let rows = query.fetch_all(&self.pool).await.map_err(db)?;
        Ok(rows.into_iter().map(|Json(row)| row).collect())
    }
    async fn one<T: DeserializeOwned + Send + Unpin + 'static>(
        &self,
        query: QueryScalar<'_, Postgres, Json<T>, PgArguments>,
    ) -> Result<Option<T>, AdminError> {
        let row = query.fetch_optional(&self.pool).await.map_err(db)?;
        Ok(row.map(|Json(row)| row))
    }
}

/// Sanctions with their columns named as the domain row names them.
macro_rules! sanctions {
    ($condition:literal) => {
        concat!(
            "SELECT to_jsonb(v) FROM (SELECT id,account_id,kind,reason_code AS reason,starts_at,ends_at,",
            "lifted_at,lift_reason_code AS lift_reason,issued_by_operator AS issued_by,",
            "lifted_by_operator AS lifted_by FROM ops_read.account_sanctions ",
            $condition,
            ") v"
        )
    };
}

/// Reports with their columns named as the domain row names them, oldest or newest first.
macro_rules! reports {
    ($compare:literal, $order:literal) => {
        concat!(
            "SELECT to_jsonb(v) FROM (SELECT id,reason_code AS reason,context_kind,context_id,",
            "target_account_id AS target_id,target_nickname,reported_text,created_at,status,",
            "resolved_at,CASE status ",
            "WHEN 'dismissed' THEN jsonb_build_object('outcome','dismissed','reason',resolution_reason) ",
            "WHEN 'actioned' THEN jsonb_build_object('outcome','actioned','reason',resolution_reason,",
            "'sanction_id',sanction_id) END AS resolution,",
            "resolved_by_operator AS resolved_by,target_reports FROM ops_read.player_reports ",
            "WHERE ($1::text IS NULL OR status=$1) AND ($2::text IS NULL OR reason_code=$2) ",
            "AND ($3::bigint IS NULL OR (created_at,id) ",
            $compare,
            " ($3,$4)) ORDER BY created_at ",
            $order,
            ",id ",
            $order,
            " LIMIT $5) v"
        )
    };
}

#[derive(Deserialize)]
struct Found {
    #[serde(flatten)]
    account: AccountSummary,
    nickname_key: String,
}

impl ReadModel for PgReadModel {
    fn recovery(&self) -> PortFuture<'_, RecoveryState> {
        Box::pin(async move {
            self.one(sqlx::query_scalar(
                "SELECT to_jsonb(state) FROM ops_read.recovery_state",
            ))
            .await?
            .ok_or(AdminError::Unavailable)
        })
    }

    fn account(&self, id: Uuid) -> PortFuture<'_, Option<AccountSummary>> {
        Box::pin(async move {
            self.one(
                sqlx::query_scalar(
                    "SELECT to_jsonb(v) FROM (
                       SELECT id,nickname,created_on,last_seen_on FROM ops_read.account_lookup WHERE id=$1) v",
                )
                .bind(id),
            )
            .await
        })
    }

    fn accounts(
        &self,
        prefix: String,
        after: Option<SearchCursor>,
        limit: i64,
    ) -> PortFuture<'_, Vec<(AccountSummary, SearchCursor)>> {
        Box::pin(async move {
            let (id, key) = after.map(|after| (after.id, after.nickname_key)).unzip();
            // The byte-ordered range uses the index, which LIKE could not do through the view.
            let rows: Vec<Found> = self
                .many(
                    sqlx::query_scalar(
                        "SELECT to_jsonb(v) FROM (
                           SELECT id,nickname,created_on,last_seen_on,nickname_key FROM ops_read.account_lookup
                           WHERE nickname_key ~>=~ lower($1) AND nickname_key ~<~ (lower($1)||chr(1114111))
                             AND ($2::text IS NULL OR nickname_key ~>~ $2 OR (nickname_key=$2 AND id>$3))
                           ORDER BY nickname_key USING ~<~, id LIMIT $4) v",
                    )
                    .bind(prefix)
                    .bind(key)
                    .bind(id)
                    .bind(limit),
                )
                .await?;
            Ok(rows
                .into_iter()
                .map(|row| {
                    let cursor = SearchCursor {
                        id: row.account.id,
                        nickname_key: row.nickname_key,
                    };
                    (row.account, cursor)
                })
                .collect())
        })
    }

    fn account_matches(&self, id: Uuid) -> PortFuture<'_, Vec<AccountMatch>> {
        Box::pin(async move {
            self.many(
                sqlx::query_scalar(
                    "SELECT to_jsonb(v) FROM (
                       SELECT m.match_id,CASE WHEN m.is_room THEN 'room' ELSE 'duel' END AS mode,
                         m.participant_count AS participants,m.with_bot,m.reason,m.ended_at,
                         p.outcome,p.opened_safe,p.rank,p.tied,p.forfeited
                       FROM ops_read.match_participants p JOIN ops_read.match_summary m USING(match_id)
                       WHERE p.account_id=$1 ORDER BY m.ended_at DESC,m.match_id LIMIT 20) v",
                )
                .bind(id),
            )
            .await
        })
    }

    fn account_dailies(&self, id: Uuid) -> PortFuture<'_, (i32, i32)> {
        Box::pin(async move {
            self.one(
                sqlx::query_scalar(
                    "SELECT jsonb_build_array(count(*),count(*) FILTER (WHERE invalidated))
                     FROM ops_read.daily_records WHERE account_id=$1",
                )
                .bind(id),
            )
            .await?
            .ok_or(AdminError::Unavailable)
        })
    }

    fn sanctions(&self, account: Uuid) -> PortFuture<'_, Vec<SanctionRow>> {
        Box::pin(async move {
            self.many(
                sqlx::query_scalar(sanctions!("WHERE account_id=$1 ORDER BY starts_at DESC,id"))
                    .bind(account),
            )
            .await
        })
    }

    fn sanction(&self, id: Uuid) -> PortFuture<'_, Option<SanctionRow>> {
        Box::pin(async move {
            self.one(sqlx::query_scalar(sanctions!("WHERE id=$1")).bind(id))
                .await
        })
    }

    fn match_detail(&self, id: Uuid) -> PortFuture<'_, Option<MatchDetail>> {
        Box::pin(async move {
            self.one(
                sqlx::query_scalar(
                    "SELECT to_jsonb(v) FROM (
                       SELECT match_id,CASE WHEN is_room THEN 'room' ELSE 'duel' END AS mode,
                         participant_count AS participants,rules_hash,ended_at,duration_ms,reason
                       FROM ops_read.match_summary WHERE match_id=$1) v",
                )
                .bind(id),
            )
            .await
        })
    }

    fn match_players(&self, id: Uuid) -> PortFuture<'_, Vec<MatchPlayer>> {
        Box::pin(async move {
            self.many(
                sqlx::query_scalar(
                    "SELECT to_jsonb(v) FROM (
                       SELECT seat,CASE WHEN is_bot THEN 'bot' ELSE 'account' END AS kind,
                         account_id,nickname,outcome,opened_safe,rank,tied,forfeited
                       FROM ops_read.match_participants WHERE match_id=$1) v",
                )
                .bind(id),
            )
            .await
        })
    }

    fn dailies(&self) -> PortFuture<'_, Vec<DailyDay>> {
        Box::pin(async move {
            self.many(sqlx::query_scalar(
                "SELECT to_jsonb(v) FROM (
                   SELECT daily_id,day,completions,timed FROM ops_read.daily_status
                   ORDER BY day DESC,daily_id LIMIT 14) v",
            ))
            .await
        })
    }

    fn daily_records(&self, daily: String) -> PortFuture<'_, Vec<DailyRecord>> {
        Box::pin(async move {
            // The order of the public time ranking.
            self.many(
                sqlx::query_scalar(
                    "SELECT to_jsonb(v) FROM (
                       SELECT completion_id,account_id,nickname,mistakes,verified_elapsed_ms AS elapsed_ms,completed_at,invalidated
                       FROM ops_read.daily_records
                       WHERE daily_id=$1 AND nickname IS NOT NULL AND verified_elapsed_ms IS NOT NULL
                       ORDER BY verified_elapsed_ms,mistakes,completed_at,completion_id LIMIT 50) v",
                )
                .bind(daily),
            )
            .await
        })
    }

    fn recent_activity(&self) -> PortFuture<'_, Option<RecentActivity>> {
        Box::pin(async move {
            self.one(sqlx::query_scalar(
                "SELECT to_jsonb(v) FROM (
                   SELECT completed_matches,stopped_matches,new_accounts FROM ops_read.recent_activity) v",
            ))
            .await
        })
    }

    fn weekly(&self) -> PortFuture<'_, Vec<WeeklyMetric>> {
        Box::pin(async move {
            self.many(sqlx::query_scalar(
                "SELECT to_jsonb(v) FROM (
                   SELECT period AS week,computed_at,complete,participants,repeat_accounts,
                     human_participations,bot_participations
                   FROM ops_read.metrics WHERE metric='weekly_nsm' ORDER BY period DESC LIMIT 8) v",
            ))
            .await
        })
    }

    fn returning(&self) -> PortFuture<'_, Option<ReturnMetric>> {
        Box::pin(async move {
            self.one(sqlx::query_scalar(
                "SELECT to_jsonb(v) FROM (
                   SELECT period AS cohort,computed_at,complete,sample_size,retained
                   FROM ops_read.metrics WHERE metric='d7' ORDER BY period DESC LIMIT 1) v",
            ))
            .await
        })
    }

    fn job_runs(&self) -> PortFuture<'_, Vec<JobRunView>> {
        Box::pin(async move {
            // Bounded: 20 per job plus the newest of each outcome, whatever the table holds.
            self.many(sqlx::query_scalar(
                "SELECT to_jsonb(v) FROM (
                   SELECT job,step,outcome,result_code,started_at,finished_at FROM (
                     SELECT r.*,
                       row_number() OVER (PARTITION BY job ORDER BY finished_at DESC,started_at DESC,step DESC) AS newest,
                       row_number() OVER (PARTITION BY job,outcome ORDER BY finished_at DESC,started_at DESC,step DESC) AS of_outcome
                     FROM ops_read.job_runs r) ranked
                   WHERE newest<=20 OR of_outcome=1) v",
            ))
            .await
        })
    }

    fn nicknames(&self, ids: Vec<Uuid>) -> PortFuture<'_, Vec<(Uuid, String)>> {
        Box::pin(async move {
            sqlx::query_as(
                "SELECT id,nickname FROM ops_read.account_lookup WHERE id=ANY($1) AND nickname IS NOT NULL",
            )
            .bind(ids)
            .fetch_all(&self.pool)
            .await
            .map_err(db)
        })
    }

    fn service(&self) -> PortFuture<'_, ServiceRows> {
        Box::pin(async move {
            let (notices, windows, switches) = tokio::try_join!(
                self.many(sqlx::query_scalar(
                    "SELECT to_jsonb(v) FROM (
                       SELECT id,kind,state,starts_at,ends_at,withdrawn_at,reason_code AS reason,
                              created_by_operator AS created_by,withdrawn_by_operator AS withdrawn_by,texts
                       FROM ops_read.service_notices ORDER BY starts_at DESC,id LIMIT 50) v"
                )),
                self.many(sqlx::query_scalar(
                    "SELECT to_jsonb(v) FROM (
                       SELECT id,state,starts_at,ends_at,ended_early,reason_code AS reason,
                              close_reason_code AS close_reason,created_by_operator AS created_by,
                              closed_by_operator AS closed_by
                       FROM ops_read.maintenance_windows ORDER BY starts_at DESC,id LIMIT 50) v"
                )),
                self.many(sqlx::query_scalar(
                    "SELECT to_jsonb(v) FROM (
                       SELECT key,enabled,revision,reason_code AS reason,updated_at,
                              updated_by_operator AS updated_by
                       FROM ops_read.service_switches) v"
                )),
            )?;
            Ok(ServiceRows {
                notices,
                windows,
                switches,
            })
        })
    }

    fn reports(
        &self,
        filter: ReportFilter,
        reason: Option<ActionReason>,
        after: Option<ReportCursor>,
        limit: i64,
    ) -> PortFuture<'_, Vec<ReportRow>> {
        Box::pin(async move {
            let query = sqlx::query_scalar(if filter.oldest_first() {
                reports!(">", "ASC")
            } else {
                reports!("<", "DESC")
            });
            self.many(
                query
                    .bind(filter.status().map(|status| status.as_str()))
                    .bind(reason.map(ActionReason::as_str))
                    .bind(after.map(|after| after.created_at))
                    .bind(after.map(|after| after.id))
                    .bind(limit),
            )
            .await
        })
    }

    fn command_receipts(&self, days: i64, settling: i64) -> PortFuture<'_, ReceiptWindow> {
        Box::pin(async move {
            self.one(
                sqlx::query_scalar(
                    "WITH w AS (SELECT floor(EXTRACT(EPOCH FROM now()))::bigint - $2 AS until,
                                       floor(EXTRACT(EPOCH FROM now()))::bigint - $1 * 86400 AS since)
                     SELECT jsonb_build_object('from', w.since, 'until', w.until, 'receipts', coalesce((
                       SELECT jsonb_agg(to_jsonb(r) ORDER BY r.accepted_at, r.command_key)
                       FROM (SELECT command_key, command_kind, accepted_at FROM ops_read.command_receipts
                             WHERE accepted_at > w.since AND accepted_at <= w.until) r), '[]'::jsonb))
                     FROM w",
                )
                .bind(days)
                .bind(settling),
            )
            .await?
            .ok_or(AdminError::Unavailable)
        })
    }

    fn report_counts(&self) -> PortFuture<'_, ReportCounts> {
        Box::pin(async move {
            self.one(sqlx::query_scalar(
                "SELECT jsonb_build_object(
                   'open', count(*) FILTER (WHERE status='open'),
                   'received_day', count(*) FILTER (WHERE created_at > EXTRACT(EPOCH FROM now()) - 86400),
                   'overdue', count(*) FILTER (WHERE status='open' AND created_at <= EXTRACT(EPOCH FROM now()) - 144000),
                   'resolved_month', count(*) FILTER (WHERE resolved_at > EXTRACT(EPOCH FROM now()) - 2592000),
                   'resolution_p90', percentile_disc(0.9) WITHIN GROUP (ORDER BY resolved_at - created_at)
                     FILTER (WHERE resolved_at > EXTRACT(EPOCH FROM now()) - 2592000),
                   'open_by_reason', coalesce((
                     SELECT jsonb_agg(jsonb_build_object('reason', reason_code, 'open', open))
                     FROM (SELECT reason_code, count(*) AS open FROM ops_read.player_reports
                           WHERE status='open' GROUP BY reason_code) c), '[]'::jsonb))
                 FROM ops_read.player_reports",
            ))
            .await?
            .ok_or(AdminError::Unavailable)
        })
    }
}
