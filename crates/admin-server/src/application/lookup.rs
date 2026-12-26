use crate::{
    domain::{
        AdminError, AuditAction, AuditRecord, AuditTarget, REPORT_PAGE, ReportCursor, ReportFilter,
        SanctionRow, SearchCursor, SearchTerm, fill_seats, summarize_jobs,
    },
    ports::{At, CurrentSession, ReadModel, Store},
};
use liar_admin_protocol::{
    AccountDetail, ActionReason, DailyDay, DailyRecord, DashboardView, JobsView, LiveStatus,
    MatchDetail, RecoveryState, ReportQueue, ReportSummary, SanctionView, SearchResults,
    ServiceView,
};
use std::{collections::HashMap, sync::Arc};
use uuid::Uuid;

const SEARCH_PAGE: usize = 20;

/// Read-only questions about players and matches. The database refuses the same things again:
/// its read role reaches views that are empty during a recovery.
pub struct LookupService {
    reads: Arc<dyn ReadModel>,
    store: Arc<dyn Store>,
}
impl LookupService {
    pub fn new(reads: Arc<dyn ReadModel>, store: Arc<dyn Store>) -> Self {
        Self { reads, store }
    }

    async fn require_active(&self) -> Result<(), AdminError> {
        match self.reads.recovery().await? {
            RecoveryState::Active => Ok(()),
            RecoveryState::Quarantined | RecoveryState::Sealed => Err(AdminError::Quarantined),
        }
    }

    pub async fn search(
        &self,
        term: &str,
        after: Option<&str>,
    ) -> Result<SearchResults, AdminError> {
        let term = SearchTerm::parse(term)?;
        let after = after.map(SearchCursor::parse).transpose()?;
        self.require_active().await?;
        match term {
            SearchTerm::Id(id) => Ok(SearchResults {
                accounts: self.reads.account(id).await?.into_iter().collect(),
                match_id: self
                    .reads
                    .match_detail(id)
                    .await?
                    .map(|found| found.match_id),
                next: None,
            }),
            SearchTerm::NicknamePrefix(prefix) => {
                let mut rows = self
                    .reads
                    .accounts(prefix, after, SEARCH_PAGE as i64 + 1)
                    .await?;
                let next = (rows.len() > SEARCH_PAGE).then(|| rows[SEARCH_PAGE - 1].1.encode());
                rows.truncate(SEARCH_PAGE);
                Ok(SearchResults {
                    accounts: rows.into_iter().map(|(account, _)| account).collect(),
                    match_id: None,
                    next,
                })
            }
        }
    }

    pub async fn account(
        &self,
        session: &CurrentSession,
        id: Uuid,
        at: At,
    ) -> Result<AccountDetail, AdminError> {
        self.require_active().await?;
        let account = self.reads.account(id).await?.ok_or(AdminError::NotFound)?;
        let (daily_records, daily_invalidated) = self.reads.account_dailies(id).await?;
        let detail = AccountDetail {
            account,
            matches: self.reads.account_matches(id).await?,
            daily_records,
            daily_invalidated,
            sanctions: self.sanctions(id, at.now).await?,
        };
        self.viewed(
            session,
            AuditAction::AccountViewed,
            AuditTarget::Account(id),
            at,
        )
        .await?;
        Ok(detail)
    }

    pub async fn match_detail(
        &self,
        session: &CurrentSession,
        id: Uuid,
        at: At,
    ) -> Result<MatchDetail, AdminError> {
        self.require_active().await?;
        let mut found = self
            .reads
            .match_detail(id)
            .await?
            .ok_or(AdminError::NotFound)?;
        let players = self.reads.match_players(id).await?;
        found.players = fill_seats(found.participants, players);
        self.viewed(
            session,
            AuditAction::MatchViewed,
            AuditTarget::Match(id),
            at,
        )
        .await?;
        Ok(found)
    }

    /// The queue is listed like a search, unaudited; opening a target's page is recorded.
    pub async fn reports(
        &self,
        filter: ReportFilter,
        reason: Option<ActionReason>,
        after: Option<&str>,
        now: i64,
    ) -> Result<ReportQueue, AdminError> {
        let after = after.map(ReportCursor::parse).transpose()?;
        self.require_active().await?;
        let (rows, counts, operators) = tokio::join!(
            self.reads
                .reports(filter, reason, after, REPORT_PAGE as i64 + 1),
            self.reads.report_counts(),
            self.store.operators(),
        );
        let mut rows = rows?;
        let next = (rows.len() > REPORT_PAGE).then(|| rows[REPORT_PAGE - 1].cursor().encode());
        rows.truncate(REPORT_PAGE);
        let names: HashMap<_, _> = operators?
            .into_iter()
            .map(|operator| (operator.id, operator.display_name))
            .collect();
        Ok(ReportQueue {
            now,
            summary: counts?.summary(),
            reports: rows.into_iter().map(|row| row.view(&names)).collect(),
            next,
        })
    }

    /// Operators are named as they are called now; one that is gone is nobody.
    async fn sanctions(&self, account: Uuid, now: i64) -> Result<Vec<SanctionView>, AdminError> {
        let rows = self.reads.sanctions(account).await?;
        if rows.is_empty() {
            return Ok(Vec::new());
        }
        let names: HashMap<_, _> = self
            .store
            .operators()
            .await?
            .into_iter()
            .map(|operator| (operator.id, operator.display_name))
            .collect();
        let name = |id: Option<Uuid>| id.and_then(|id| names.get(&id).cloned());
        Ok(rows
            .into_iter()
            .map(|row: SanctionRow| SanctionView {
                state: row.state(now),
                id: row.id,
                kind: row.kind,
                reason: row.reason,
                starts_at: row.starts_at,
                ends_at: row.ends_at,
                lifted_at: row.lifted_at,
                lift_reason: row.lift_reason,
                issued_by: name(row.issued_by),
                lifted_by: name(row.lifted_by),
            })
            .collect())
    }

    /// Recorded before the answer is given: without the row, nothing is shown.
    async fn viewed(
        &self,
        session: &CurrentSession,
        action: AuditAction,
        target: AuditTarget,
        at: At,
    ) -> Result<(), AdminError> {
        let record = AuditRecord::succeeded(at.request_id, session.operator_id, action);
        self.store.append(record.on(target), at.now).await
    }

    pub async fn dailies(&self) -> Result<Vec<DailyDay>, AdminError> {
        self.require_active().await?;
        self.reads.dailies().await
    }

    pub async fn daily_records(&self, daily: String) -> Result<Vec<DailyRecord>, AdminError> {
        self.require_active().await?;
        self.reads.daily_records(daily).await
    }

    /// About the service, not about anyone, so it stays open during a recovery.
    pub async fn jobs(&self, now: i64) -> Result<JobsView, AdminError> {
        Ok(JobsView {
            now,
            jobs: summarize_jobs(self.reads.job_runs().await?),
        })
    }

    /// Notices, maintenance and switches, with the game server's admission and match counts.
    /// Open during a recovery: a window may have to be set while one is checked.
    pub async fn service(
        &self,
        now: i64,
        live: impl Future<Output = LiveStatus>,
    ) -> Result<ServiceView, AdminError> {
        let (live, rows, operators) =
            tokio::join!(live, self.reads.service(), self.store.operators());
        let names: HashMap<_, _> = operators?
            .into_iter()
            .map(|operator| (operator.id, operator.display_name))
            .collect();
        Ok(rows?.view(now, live, &names))
    }

    /// The queue's summary alone, for the menu. Player data, so it closes during a recovery.
    pub async fn report_summary(&self) -> Result<ReportSummary, AdminError> {
        self.require_active().await?;
        Ok(self.reads.report_counts().await?.summary())
    }

    /// Works during a recovery too: it is where operators learn about it. The game server is
    /// asked while the views are read, so a slow answer from it adds no time of its own.
    pub async fn dashboard(
        &self,
        now: i64,
        live: impl Future<Output = LiveStatus>,
    ) -> Result<DashboardView, AdminError> {
        let (live, recovery, activity, weekly, returning, service, reports) = tokio::join!(
            live,
            self.reads.recovery(),
            self.reads.recent_activity(),
            self.reads.weekly(),
            self.reads.returning(),
            self.reads.service(),
            self.reads.report_counts(),
        );
        let recovery = recovery?;
        // The report view is empty during a recovery; an empty queue would read as none open.
        let reports = reports?.summary();
        Ok(DashboardView {
            now,
            recovery,
            activity: activity?,
            weekly: weekly?,
            returning: returning?,
            live,
            service: service?.summary(),
            reports: (recovery == RecoveryState::Active).then_some(reports),
        })
    }
}
