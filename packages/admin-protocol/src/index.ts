// Generated from Rust; do not edit.
export type Role = "viewer" | "moderator" | "owner";
export type Permission = "read_own_access" | "manage_own_sessions" | "manage_own_passkeys" | "read_operations" | "read_players" | "read_own_audit" | "read_all_audit" | "read_operators" | "manage_operators" | "issue_sanctions" | "issue_permanent_sanctions" | "manage_notices" | "manage_service" | "void_matches";
export type Environment = "production" | "staging" | "development";
export type OperatorStatus = "active" | "disabled";
export type OperatorView = { id: string, display_name: string, role: Role, status: OperatorStatus, created_at: number, disabled_at: number | null, revision: number, };
export type SessionView = { environment: Environment, operator_id: string, session_id: string, display_name: string, role: Role, permissions: Array<Permission>, now: number, idle_expires_at: number, absolute_expires_at: number, reauth_until: number | null, };
export type EntryView = { environment: Environment, };
export type RedeemInvitation = { code: string, };
export type PasskeyOptions = { options: unknown, };
export type PasskeyAssertion = { credential: unknown, };
export type EnrollOperator = { display_name: string, passkey_label: string, credential: unknown, };
export type AddPasskey = { label: string, credential: unknown, };
export type PasskeyView = { id: string, label: string, created_at: number, last_used_at: number | null, };
export type OwnSessionView = { id: string, current: boolean, created_at: number, last_seen_at: number, absolute_expires_at: number, };
export type CreateInvitation = { role: Role,
/**
 * The disabled operator this invitation brings back; none invites someone new.
 */
returning_operator_id?: string, };
export type InvitationView = { code: string, role: Role, expires_at: number, };
export type ChangeRole = { role: Role, revision: number, };
export type DisableOperator = { revision: number, };
export type AuditAction = "login.succeeded" | "login.denied" | "login.ended" | "reauth.succeeded" | "reauth.denied" | "request.denied" | "operator.enrolled" | "operator.invited" | "operator.role_changed" | "operator.disabled" | "operator.reactivated" | "passkey.added" | "passkey.removed" | "session.revoked" | "account.viewed" | "match.viewed" | "sanction.nickname_reset" | "sanction.suspend" | "sanction.exclude_ranking" | "sanction.lift" | "daily.invalidate" | "daily.restore" | "notice.publish" | "notice.withdraw" | "maintenance.schedule" | "maintenance.cancel" | "maintenance.end_now" | "switch.set" | "report.resolve" | "room.close" | "room.reset_name" | "match.void";
export type AuditOutcome = "requested" | "succeeded" | "failed" | "denied";
export type AuditEventView = { id: string, occurred_at: number, operator_id: string | null, operator_name: string | null, action: string, target_kind: string | null, target_ref: string | null, outcome: AuditOutcome, reason_code: string | null, detail: Record<string, string>, };
export type AuditPage = { events: Array<AuditEventView>, next_before: string | null, };
export type RecoveryState = "active" | "quarantined" | "sealed";
export type MatchMode = "duel" | "room";
export type MatchEnd = "clear" | "timeout" | "forfeit" | "abandoned" | "server_failure" | "cancelled" | "operator_void";
export type MatchOutcome = "win" | "loss" | "draw" | "abort" | "cancelled";
export type AccountSummary = { id: string,
/**
 * None until the player has finished choosing a name.
 */
nickname: string | null, created_on: string, last_seen_on: string, };
export type SearchResults = { accounts: Array<AccountSummary>,
/**
 * The searched identifier when it belongs to a finished match.
 */
match_id: string | null,
/**
 * Sent back unchanged to read the next page.
 */
next: string | null, };
export type ReportStatus = "open" | "actioned" | "dismissed";
export type ReportContextKind = "match" | "room";
export type ReportView = { id: string, reason: ActionReason, context_kind: ReportContextKind, context_id: string, target_id: string,
/**
 * The target's name now; null when it has none.
 */
target_nickname: string | null,
/**
 * The name shown when the report was sent, for the two reasons about a name.
 */
reported_text: string | null, created_at: number, status: ReportStatus, resolved_at: number | null, resolution: ReportResolution | null,
/**
 * The operator who decided it, by their current name; null when they are gone.
 */
resolved_by: string | null,
/**
 * Kept reports that name the same target, this one included.
 */
target_reports: number, };
export type ReportReasonCount = { reason: ActionReason, open: number, };
export type ReportSummary = { open: number,
/**
 * Received in the last 24 hours.
 */
received_day: number,
/**
 * Open for more than 40 hours, of the 48 a report should wait at most.
 */
overdue: number,
/**
 * Open reports for each reason, in the order of the reasons.
 */
by_reason: Array<ReportReasonCount>,
/**
 * Reports decided in the last 30 days, whenever they came in.
 */
resolved_month: number,
/**
 * Seconds from receipt to decision within which 90% of those were decided (nearest rank).
 * None when nothing was decided; open reports are not part of it.
 */
resolution_p90: number | null, };
export type ReportQueue = { now: number, summary: ReportSummary, reports: Array<ReportView>,
/**
 * Sent back unchanged to read the next page.
 */
next: string | null, };
export type AccountMatch = { match_id: string, mode: MatchMode, participants: number, with_bot: boolean, reason: MatchEnd, ended_at: number, outcome: MatchOutcome,
/**
 * None when the server failed before the numbers were known.
 */
opened_safe: number | null, rank: number | null, tied: boolean, forfeited: boolean, };
export type AccountDetail = { account: AccountSummary,
/**
 * Newest first, at most 20, within the 90 days results are kept.
 */
matches: Array<AccountMatch>, daily_records: number,
/**
 * Of `daily_records`, those an operator took out of the public rankings.
 */
daily_invalidated: number,
/**
 * Newest first: every measure still in force, and those that ended within a year.
 */
sanctions: Array<SanctionView>, };
export type PlayerKind = "account" | "bot" | "deleted";
export type MatchPlayer = { seat: number, kind: PlayerKind, account_id: string | null,
/**
 * The current name, which may differ from the one used in the match.
 */
nickname: string | null, outcome: MatchOutcome | null, opened_safe: number | null, rank: number | null, tied: boolean, forfeited: boolean, };
export type MatchDetail = { match_id: string, mode: MatchMode, participants: number, rules_hash: string, ended_at: number, duration_ms: number | null, reason: MatchEnd, players: Array<MatchPlayer>, };
export type DailyDay = { daily_id: string, day: string, completions: number,
/**
 * Completions with a time the server verified; only these are ranked by time.
 */
timed: number, };
export type DailyRecord = { completion_id: string, account_id: string, nickname: string, mistakes: number, elapsed_ms: number, completed_at: number,
/**
 * Out of the public rankings until an operator restores it.
 */
invalidated: boolean, };
export type RecentActivity = { completed_matches: number,
/**
 * Cancelled or ended by a server failure: the same line the game draws for a played match.
 */
stopped_matches: number, new_accounts: number, };
export type WeeklyMetric = { week: string, computed_at: number, complete: boolean, participants: number, repeat_accounts: number, human_participations: number, bot_participations: number, };
export type ReturnMetric = { cohort: string, computed_at: number, complete: boolean, sample_size: number, retained: number | null, };
export type Admission = "open" | "scheduled" | "paused" | "draining";
export type LiveSnapshot = { observed_at: number, ready: boolean, admission: Admission, duel_matches: number, bot_matches: number, race_matches: number,
/**
 * Multiplayer rounds whose boards and seats are still being prepared.
 */
preparing_races: number, connections: number, connection_limit: number,
/**
 * Players waiting for a quick match.
 */
queued: number,
/**
 * One-on-one rooms entered by code; they have no title or host to list.
 */
invite_rooms: number,
/**
 * Rooms in any phase but playing.
 */
waiting_rooms: number, playing_rooms: number, ready_boards: number, board_limit: number, };
export type LiveState = "available" | "unavailable";
export type LiveStatus = { state: LiveState,
/**
 * When the shown snapshot was taken, or, while unavailable, when the last one was.
 */
observed_at: number | null, snapshot: LiveSnapshot | null, };
export type MissingAudit = { command_key: string,
/**
 * The game's name for the command, such as `sanction_issue`.
 */
command_kind: string, accepted_at: number, };
export type AuditReconciliation = { now: number,
/**
 * Receipts accepted after `from` and up to `until`, by the database clock.
 */
from: number, until: number, receipts: number,
/**
 * Of those, the ones with a succeeded audit of the same key.
 */
audited: number,
/**
 * Oldest first, at most 50.
 */
missing: Array<MissingAudit>, };
export type WindowSpan = { id: string, starts_at: number, ends_at: number, };
export type ServiceSummary = {
/**
 * Of the windows pausing admission now, the one that ends last.
 */
active_window: WindowSpan | null,
/**
 * Of the windows still to come, the one that starts first.
 */
next_window: WindowSpan | null, showing_notices: number, scheduled_notices: number,
/**
 * In the order the game names its switches.
 */
disabled_switches: Array<SwitchKey>, };
export type DashboardView = { now: number, recovery: RecoveryState,
/**
 * None while player data is closed, which is not the same as zero.
 */
activity: RecentActivity | null,
/**
 * Newest first, at most 8. Empty when nothing was computed yet.
 */
weekly: Array<WeeklyMetric>, returning: ReturnMetric | null, live: LiveStatus,
/**
 * About the service rather than anyone, so it is there during a recovery too.
 */
service: ServiceSummary,
/**
 * The queue's own summary; None during a recovery, which is not the same as none open.
 */
reports: ReportSummary | null, };
export type LiveRoomPhase = "waiting" | "preparing" | "countdown" | "playing" | "results";
export type LiveRoom = { room_id: string, public: boolean, title: string, capacity: number, members: number, phase: LiveRoomPhase, host_nickname: string,
/**
 * An operator closed it: it takes no one new and goes once its round is over.
 */
closing: boolean, };
export type LiveRooms = { rooms: Array<LiveRoom>,
/**
 * The last room ID of this page when more follow.
 */
next: string | null, };
export type LiveMatchKind = "duel" | "bot" | "race";
export type SeatConnection = "connected" | "reconnecting" | "left";
export type LiveParticipant = { account_id: string | null, nickname: string | null, opened_safe: number | null, connection: SeatConnection | null, };
export type LiveMatchView = { match_id: string, kind: LiveMatchKind, elapsed_seconds: number,
/**
 * Safe cells on each board, from the public rules.
 */
safe_cells: number | null, participants: Array<LiveParticipant>, };
export type LiveMatchesView = { matches: Array<LiveMatchView>, next: string | null, };
export type JobName = "backup" | "ledger" | "retention" | "metrics";
export type RunOutcome = "succeeded" | "failed";
export type JobRunView = { job: JobName, step: string, outcome: RunOutcome, result_code: string, started_at: number, finished_at: number, };
export type JobStatus = { job: JobName, last_succeeded: JobRunView | null, last_failed: JobRunView | null,
/**
 * Newest first, at most 20.
 */
recent: Array<JobRunView>, };
export type JobsView = { now: number,
/**
 * Every job, in the order of `JobName::ALL`.
 */
jobs: Array<JobStatus>, };
export type AdminErrorCode = "invalid" | "unauthenticated" | "forbidden" | "reauth_required" | "not_found" | "conflict" | "last_owner" | "limit_reached" | "invitation_invalid" | "passkey_rejected" | "rate_limited" | "confirmation_mismatch" | "quarantined" | "live_unavailable" | "unavailable";
export type AdminErrorView = { error: AdminErrorCode, };
export type SanctionKind = "play_suspension" | "ranking_exclusion" | "nickname_reset";
export type SanctionState = "active" | "ended" | "lifted" | "applied";
export type SanctionView = { id: string, kind: SanctionKind, reason: ActionReason, state: SanctionState, starts_at: number,
/**
 * Null for a measure without an end.
 */
ends_at: number | null, lifted_at: number | null, lift_reason: ReversalReason | null, issued_by: string | null, lifted_by: string | null, };
export type SanctionDuration = "1d" | "3d" | "7d" | "30d" | "permanent";
export type ActionReason = "offensive_nickname" | "offensive_room_name" | "abusive_play" | "cheating_suspected";
export type ReversalReason = "issued_in_error" | "appeal_accepted" | "early_release";
export type DismissReason = "no_violation" | "insufficient_evidence";
export type VoidReason = "cheating_suspected" | "abusive_play" | "stuck_match";
export type ReportResolution = { "outcome": "dismissed", reason: DismissReason, } | { "outcome": "actioned", reason: ActionReason, sanction_id: string | null, };
export type CommandResult = "applied" | "unchanged" | "not_found" | "conflict";
export type NoticeKind = "info" | "incident";
export type NoticeText = { locale: string, title: string, body: string, };
export type ServiceReason = "planned_maintenance" | "incident_response" | "service_announcement" | "abuse_mitigation" | "issued_in_error";
export type SwitchKey = "quick_match" | "friend_rooms" | "multiplayer_rooms" | "bot_backfill" | "daily_official" | "player_reports" | "ads";
export type ConsoleCommand = { "kind": "account_reset_nickname", account_id: string, reason: ActionReason, } | { "kind": "account_suspend", account_id: string, duration: SanctionDuration, reason: ActionReason, } | { "kind": "account_exclude_ranking", account_id: string, duration: SanctionDuration, reason: ActionReason, } | { "kind": "sanction_lift", sanction_id: string, reason: ReversalReason, } | { "kind": "daily_invalidate", completion_id: string, reason: ActionReason, } | { "kind": "daily_restore", completion_id: string, reason: ReversalReason, } | { "kind": "notice_publish", notice_id: string, notice_kind: NoticeKind,
/**
 * Null starts the notice when the game server accepts it.
 */
starts_at: number | null, ends_at: number, texts: Array<NoticeText>, reason: ServiceReason, } | { "kind": "notice_withdraw", notice_id: string, reason: ServiceReason, } | { "kind": "maintenance_schedule", window_id: string, starts_at: number, ends_at: number, texts: Array<NoticeText>, reason: ServiceReason, } | { "kind": "maintenance_cancel", window_id: string, reason: ServiceReason, } | { "kind": "maintenance_end_now", window_id: string, reason: ServiceReason, } | { "kind": "switch_set", key: SwitchKey, enabled: boolean, revision: number, reason: ServiceReason, } | { "kind": "report_resolve", report_id: string, resolution: ReportResolution, } | { "kind": "room_close", room_id: string, reason: ActionReason, } | { "kind": "room_reset_name", room_id: string, reason: ActionReason, } | { "kind": "match_void", match_id: string, reason: VoidReason, };
export type CommandSubmission = { command_key: string, command: ConsoleCommand, memo: string | null, confirmation: string | null, };
export type CommandOutcome = { result: CommandResult,
/**
 * The sanction, daily record, notice, maintenance window, report, room or match the
 * command acted on.
 */
result_ref: string | null, };
export type ServiceNoticeKind = "info" | "incident" | "maintenance";
export type NoticeState = "scheduled" | "showing" | "ended" | "withdrawn";
export type NoticeView = { id: string, kind: ServiceNoticeKind, state: NoticeState, starts_at: number, ends_at: number, withdrawn_at: number | null, reason: ServiceReason, created_by: string | null, withdrawn_by: string | null,
/**
 * English first, then the languages in the order the game offers them.
 */
texts: Array<NoticeText>, };
export type WindowState = "scheduled" | "active" | "ended" | "cancelled";
export type WindowView = { id: string, state: WindowState, starts_at: number,
/**
 * Moved to the moment it was ended early.
 */
ends_at: number, ended_early: boolean, reason: ServiceReason, close_reason: ServiceReason | null, created_by: string | null, closed_by: string | null, };
export type SwitchView = { key: SwitchKey, enabled: boolean, revision: number, reason: ServiceReason | null, updated_at: number | null, updated_by: string | null, };
export type ServiceView = { now: number, live: LiveStatus, notices: Array<NoticeView>, windows: Array<WindowView>, switches: Array<SwitchView>, };
export const AUDIT_ACTIONS: readonly AuditAction[] = ["login.succeeded", "login.denied", "login.ended", "reauth.succeeded", "reauth.denied", "request.denied", "operator.enrolled", "operator.invited", "operator.role_changed", "operator.disabled", "operator.reactivated", "passkey.added", "passkey.removed", "session.revoked", "account.viewed", "match.viewed", "sanction.nickname_reset", "sanction.suspend", "sanction.exclude_ranking", "sanction.lift", "daily.invalidate", "daily.restore", "notice.publish", "notice.withdraw", "maintenance.schedule", "maintenance.cancel", "maintenance.end_now", "switch.set", "report.resolve", "room.close", "room.reset_name", "match.void"];
export const REQUEST_HEADER = "x-liar-admin";
export const BACKGROUND_HEADER = "x-liar-admin-background";
