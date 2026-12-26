//! What operators may read about players and matches. A board, seed, gauge, invitation code,
//! provider identity, session or address has no field here, so no screen can show one.
pub use liar_ops_protocol::live::{
    Admission, LiveMatchKind, LiveRoom, LiveRoomPhase, LiveRooms, LiveSnapshot, SeatConnection,
};
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use uuid::Uuid;

/// `Quarantined` while a restored database is still being checked, `Sealed` for a source that
/// was replaced by a restore. Player data can only be read when `Active`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum RecoveryState {
    Active,
    Quarantined,
    Sealed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum MatchMode {
    Duel,
    Room,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum MatchEnd {
    Clear,
    Timeout,
    Forfeit,
    Abandoned,
    ServerFailure,
    Cancelled,
    OperatorVoid,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum MatchOutcome {
    Win,
    Loss,
    Draw,
    Abort,
    Cancelled,
}

/// Dates are UTC days; the exact moment of a visit is not shown.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct AccountSummary {
    pub id: Uuid,
    /// None until the player has finished choosing a name.
    pub nickname: Option<String>,
    pub created_on: String,
    pub last_seen_on: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct SearchResults {
    pub accounts: Vec<AccountSummary>,
    /// The searched identifier when it belongs to a finished match.
    pub match_id: Option<Uuid>,
    /// Sent back unchanged to read the next page.
    pub next: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct AccountMatch {
    pub match_id: Uuid,
    pub mode: MatchMode,
    pub participants: i32,
    pub with_bot: bool,
    pub reason: MatchEnd,
    #[ts(type = "number")]
    pub ended_at: i64,
    pub outcome: MatchOutcome,
    /// None when the server failed before the numbers were known.
    pub opened_safe: Option<i32>,
    pub rank: Option<i32>,
    pub tied: bool,
    pub forfeited: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct AccountDetail {
    pub account: AccountSummary,
    /// Newest first, at most 20, within the 90 days results are kept.
    pub matches: Vec<AccountMatch>,
    pub daily_records: i32,
    /// Of `daily_records`, those an operator took out of the public rankings.
    pub daily_invalidated: i32,
    /// Newest first: every measure still in force, and those that ended within a year.
    pub sanctions: Vec<SanctionView>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum SanctionKind {
    PlaySuspension,
    RankingExclusion,
    /// Takes effect at once and has no period.
    NicknameReset,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum SanctionState {
    Active,
    Ended,
    Lifted,
    /// A nickname reset, which is done the moment it is issued.
    Applied,
}

/// Operators are named by their current display name; a removed one shows as null.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct SanctionView {
    pub id: Uuid,
    pub kind: SanctionKind,
    pub reason: crate::ActionReason,
    pub state: SanctionState,
    #[ts(type = "number")]
    pub starts_at: i64,
    /// Null for a measure without an end.
    #[ts(type = "number | null")]
    pub ends_at: Option<i64>,
    #[ts(type = "number | null")]
    pub lifted_at: Option<i64>,
    pub lift_reason: Option<crate::ReversalReason>,
    pub issued_by: Option<String>,
    pub lifted_by: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum ReportStatus {
    Open,
    Actioned,
    Dismissed,
}
impl ReportStatus {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Open => "open",
            Self::Actioned => "actioned",
            Self::Dismissed => "dismissed",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum ReportContextKind {
    Match,
    Room,
}

/// A report as the queue shows it. Who sent it is not part of it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ReportView {
    pub id: Uuid,
    pub reason: crate::ActionReason,
    pub context_kind: ReportContextKind,
    pub context_id: Uuid,
    pub target_id: Uuid,
    /// The target's name now; null when it has none.
    pub target_nickname: Option<String>,
    /// The name shown when the report was sent, for the two reasons about a name.
    pub reported_text: Option<String>,
    #[ts(type = "number")]
    pub created_at: i64,
    pub status: ReportStatus,
    #[ts(type = "number | null")]
    pub resolved_at: Option<i64>,
    pub resolution: Option<crate::ReportResolution>,
    /// The operator who decided it, by their current name; null when they are gone.
    pub resolved_by: Option<String>,
    /// Kept reports that name the same target, this one included.
    pub target_reports: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ReportReasonCount {
    pub reason: crate::ActionReason,
    pub open: i32,
}

/// About the whole queue, whatever page is shown.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ReportSummary {
    pub open: i32,
    /// Received in the last 24 hours.
    pub received_day: i32,
    /// Open for more than 40 hours, of the 48 a report should wait at most.
    pub overdue: i32,
    /// Open reports for each reason, in the order of the reasons.
    pub by_reason: Vec<ReportReasonCount>,
    /// Reports decided in the last 30 days, whenever they came in.
    pub resolved_month: i32,
    /// Seconds from receipt to decision within which 90% of those were decided (nearest rank).
    /// None when nothing was decided; open reports are not part of it.
    #[ts(type = "number | null")]
    pub resolution_p90: Option<i64>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ReportQueue {
    #[ts(type = "number")]
    pub now: i64,
    pub summary: ReportSummary,
    pub reports: Vec<ReportView>,
    /// Sent back unchanged to read the next page.
    pub next: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum PlayerKind {
    Account,
    Bot,
    /// The account was deleted, and its result with it.
    Deleted,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct MatchPlayer {
    pub seat: i32,
    pub kind: PlayerKind,
    pub account_id: Option<Uuid>,
    /// The current name, which may differ from the one used in the match.
    pub nickname: Option<String>,
    pub outcome: Option<MatchOutcome>,
    pub opened_safe: Option<i32>,
    pub rank: Option<i32>,
    pub tied: bool,
    pub forfeited: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct MatchDetail {
    pub match_id: Uuid,
    pub mode: MatchMode,
    pub participants: i32,
    pub rules_hash: String,
    #[ts(type = "number")]
    pub ended_at: i64,
    #[ts(type = "number | null")]
    pub duration_ms: Option<i64>,
    pub reason: MatchEnd,
    #[serde(default)]
    pub players: Vec<MatchPlayer>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct DailyDay {
    pub daily_id: String,
    pub day: String,
    pub completions: i32,
    /// Completions with a time the server verified; only these are ranked by time.
    pub timed: i32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct DailyRecord {
    pub completion_id: Uuid,
    pub account_id: Uuid,
    pub nickname: String,
    pub mistakes: i32,
    #[ts(type = "number")]
    pub elapsed_ms: i64,
    #[ts(type = "number")]
    pub completed_at: i64,
    /// Out of the public rankings until an operator restores it.
    pub invalidated: bool,
}

/// Counts of the last 24 hours.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct RecentActivity {
    pub completed_matches: i32,
    /// Cancelled or ended by a server failure: the same line the game draws for a played match.
    pub stopped_matches: i32,
    pub new_accounts: i32,
}

/// `complete` is false while part of the period was not collected.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct WeeklyMetric {
    pub week: String,
    #[ts(type = "number")]
    pub computed_at: i64,
    pub complete: bool,
    pub participants: i32,
    pub repeat_accounts: i32,
    pub human_participations: i32,
    pub bot_participations: i32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ReturnMetric {
    pub cohort: String,
    #[ts(type = "number")]
    pub computed_at: i64,
    pub complete: bool,
    pub sample_size: i32,
    pub retained: Option<i32>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct DashboardView {
    #[ts(type = "number")]
    pub now: i64,
    pub recovery: RecoveryState,
    /// None while player data is closed, which is not the same as zero.
    pub activity: Option<RecentActivity>,
    /// Newest first, at most 8. Empty when nothing was computed yet.
    pub weekly: Vec<WeeklyMetric>,
    pub returning: Option<ReturnMetric>,
    pub live: LiveStatus,
    /// About the service rather than anyone, so it is there during a recovery too.
    pub service: ServiceSummary,
    /// The queue's own summary; None during a recovery, which is not the same as none open.
    pub reports: Option<ReportSummary>,
}

/// A command the game server applied whose succeeded audit is not there.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct MissingAudit {
    pub command_key: Uuid,
    /// The game's name for the command, such as `sanction_issue`.
    pub command_kind: String,
    #[ts(type = "number")]
    pub accepted_at: i64,
}

/// Receipts of the week the game server keeps them, matched with succeeded audits (KR2).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct AuditReconciliation {
    #[ts(type = "number")]
    pub now: i64,
    /// Receipts accepted after `from` and up to `until`, by the database clock.
    #[ts(type = "number")]
    pub from: i64,
    #[ts(type = "number")]
    pub until: i64,
    pub receipts: i32,
    /// Of those, the ones with a succeeded audit of the same key.
    pub audited: i32,
    /// Oldest first, at most 50.
    pub missing: Vec<MissingAudit>,
}

/// A maintenance window as the dashboard names it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct WindowSpan {
    pub id: Uuid,
    #[ts(type = "number")]
    pub starts_at: i64,
    #[ts(type = "number")]
    pub ends_at: i64,
}

/// The service pages summed up from the same rows.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ServiceSummary {
    /// Of the windows pausing admission now, the one that ends last.
    pub active_window: Option<WindowSpan>,
    /// Of the windows still to come, the one that starts first.
    pub next_window: Option<WindowSpan>,
    pub showing_notices: i32,
    pub scheduled_notices: i32,
    /// In the order the game names its switches.
    pub disabled_switches: Vec<crate::SwitchKey>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum LiveState {
    Available,
    /// The game server did not answer in time; its last numbers are not shown as current.
    Unavailable,
}

/// The game server's own counts, taken from its memory.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct LiveStatus {
    pub state: LiveState,
    /// When the shown snapshot was taken, or, while unavailable, when the last one was.
    #[ts(type = "number | null")]
    pub observed_at: Option<i64>,
    pub snapshot: Option<LiveSnapshot>,
}

/// A seat: a bot has neither an account nor a name; a deleted account has no name.
/// Progress is what the seat's opponents already see; null when the game server sent none.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct LiveParticipant {
    pub account_id: Option<Uuid>,
    pub nickname: Option<String>,
    pub opened_safe: Option<u16>,
    pub connection: Option<SeatConnection>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct LiveMatchView {
    pub match_id: Uuid,
    pub kind: LiveMatchKind,
    pub elapsed_seconds: u32,
    /// Safe cells on each board, from the public rules.
    pub safe_cells: Option<u16>,
    pub participants: Vec<LiveParticipant>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct LiveMatchesView {
    pub matches: Vec<LiveMatchView>,
    pub next: Option<String>,
}

/// The scheduled jobs operators watch. Each has steps of its own, named in `step`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum JobName {
    Backup,
    Ledger,
    Retention,
    Metrics,
}
impl JobName {
    pub const ALL: [Self; 4] = [Self::Backup, Self::Ledger, Self::Retention, Self::Metrics];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum RunOutcome {
    Succeeded,
    Failed,
}

/// Codes only: a run never carries a path, key, size, count or person.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct JobRunView {
    pub job: JobName,
    pub step: String,
    pub outcome: RunOutcome,
    pub result_code: String,
    #[ts(type = "number")]
    pub started_at: i64,
    #[ts(type = "number")]
    pub finished_at: i64,
}

/// `None` means the job never reported in the last 90 days, which is not a failure.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct JobStatus {
    pub job: JobName,
    pub last_succeeded: Option<JobRunView>,
    pub last_failed: Option<JobRunView>,
    /// Newest first, at most 20.
    pub recent: Vec<JobRunView>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct JobsView {
    #[ts(type = "number")]
    pub now: i64,
    /// Every job, in the order of `JobName::ALL`.
    pub jobs: Vec<JobStatus>,
}

/// Every notice the console lists, including the ones a maintenance window made.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum ServiceNoticeKind {
    Info,
    Incident,
    Maintenance,
}

/// Read from the notice's times by the database clock.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum NoticeState {
    Scheduled,
    Showing,
    Ended,
    Withdrawn,
}

/// Operators are named by their current display name; a removed one shows as null.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct NoticeView {
    pub id: Uuid,
    pub kind: ServiceNoticeKind,
    pub state: NoticeState,
    #[ts(type = "number")]
    pub starts_at: i64,
    #[ts(type = "number")]
    pub ends_at: i64,
    #[ts(type = "number | null")]
    pub withdrawn_at: Option<i64>,
    pub reason: crate::ServiceReason,
    pub created_by: Option<String>,
    pub withdrawn_by: Option<String>,
    /// English first, then the languages in the order the game offers them.
    pub texts: Vec<crate::NoticeText>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum WindowState {
    Scheduled,
    Active,
    Ended,
    Cancelled,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct WindowView {
    pub id: Uuid,
    pub state: WindowState,
    #[ts(type = "number")]
    pub starts_at: i64,
    /// Moved to the moment it was ended early.
    #[ts(type = "number")]
    pub ends_at: i64,
    pub ended_early: bool,
    pub reason: crate::ServiceReason,
    pub close_reason: Option<crate::ServiceReason>,
    pub created_by: Option<String>,
    pub closed_by: Option<String>,
}

/// A switch never changed has no reason, time or operator.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct SwitchView {
    pub key: crate::SwitchKey,
    pub enabled: bool,
    #[ts(type = "number")]
    pub revision: i64,
    pub reason: Option<crate::ServiceReason>,
    #[ts(type = "number | null")]
    pub updated_at: Option<i64>,
    pub updated_by: Option<String>,
}

/// Notices and windows still to come or ended within 30 days, newest start first; every switch.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ServiceView {
    #[ts(type = "number")]
    pub now: i64,
    pub live: LiveStatus,
    pub notices: Vec<NoticeView>,
    pub windows: Vec<WindowView>,
    pub switches: Vec<SwitchView>,
}
