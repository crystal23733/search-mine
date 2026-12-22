// Generated from Rust; do not edit.
export type Role = "viewer" | "moderator" | "owner";
export type Permission = "read_own_access" | "manage_own_sessions" | "manage_own_passkeys" | "read_operations" | "read_players" | "read_own_audit" | "read_all_audit" | "read_operators" | "manage_operators";
export type Environment = "production" | "staging" | "development";
export type OperatorStatus = "active" | "disabled";
export type OperatorView = { id: string, display_name: string, role: Role, status: OperatorStatus, created_at: number, disabled_at: number | null, revision: number, };
export type SessionView = { environment: Environment, operator_id: string, session_id: string, display_name: string, role: Role, permissions: Array<Permission>, now: number, idle_expires_at: number, absolute_expires_at: number, reauth_until: number | null, };
export type EntryView = { environment: Environment, };
export type AuthorizationView = { authorization_url: string, };
export type RedeemInvitation = { code: string, };
export type PasskeyOptions = { options: unknown, };
export type PasskeyAssertion = { credential: unknown, };
export type EnrollOperator = { display_name: string, passkey_label: string, credential: unknown, };
export type AddPasskey = { label: string, credential: unknown, };
export type PasskeyView = { id: string, label: string, created_at: number, last_used_at: number | null, };
export type OwnSessionView = { id: string, current: boolean, created_at: number, last_seen_at: number, absolute_expires_at: number, };
export type CreateInvitation = { role: Role, };
export type InvitationView = { code: string, role: Role, expires_at: number, };
export type ChangeRole = { role: Role, revision: number, };
export type DisableOperator = { revision: number, };
export type AuditAction = "login.succeeded" | "login.denied" | "login.ended" | "reauth.succeeded" | "reauth.denied" | "request.denied" | "operator.enrolled" | "operator.invited" | "operator.role_changed" | "operator.disabled" | "passkey.added" | "passkey.removed" | "session.revoked" | "account.viewed" | "match.viewed";
export type AuditOutcome = "requested" | "succeeded" | "failed" | "denied";
export type AuditEventView = { id: string, occurred_at: number, operator_id: string | null, operator_name: string | null, action: string, target_kind: string | null, target_ref: string | null, outcome: AuditOutcome, reason_code: string | null, detail: Record<string, string>, };
export type AuditPage = { events: Array<AuditEventView>, next_before: string | null, };
export type RecoveryState = "active" | "quarantined" | "sealed";
export type MatchMode = "duel" | "room";
export type MatchEnd = "clear" | "timeout" | "forfeit" | "abandoned" | "server_failure" | "cancelled";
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
export type AccountMatch = { match_id: string, mode: MatchMode, participants: number, with_bot: boolean, reason: MatchEnd, ended_at: number, outcome: MatchOutcome,
/**
 * None when the server failed before the numbers were known.
 */
opened_safe: number | null, rank: number | null, tied: boolean, forfeited: boolean, };
export type AccountDetail = { account: AccountSummary,
/**
 * Newest first, at most 20, within the 90 days results are kept.
 */
matches: Array<AccountMatch>, daily_records: number, };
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
export type DailyRecord = { completion_id: string, account_id: string, nickname: string, mistakes: number, elapsed_ms: number, completed_at: number, };
export type RecentActivity = { completed_matches: number,
/**
 * Cancelled or ended by a server failure: the same line the game draws for a played match.
 */
stopped_matches: number, new_accounts: number, };
export type WeeklyMetric = { week: string, computed_at: number, complete: boolean, participants: number, repeat_accounts: number, human_participations: number, bot_participations: number, };
export type ReturnMetric = { cohort: string, computed_at: number, complete: boolean, sample_size: number, retained: number | null, };
export type Admission = "open" | "draining";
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
export type DashboardView = { now: number, recovery: RecoveryState,
/**
 * None while player data is closed, which is not the same as zero.
 */
activity: RecentActivity | null,
/**
 * Newest first, at most 8. Empty when nothing was computed yet.
 */
weekly: Array<WeeklyMetric>, returning: ReturnMetric | null, live: LiveStatus, };
export type LiveRoomPhase = "waiting" | "preparing" | "countdown" | "playing" | "results";
export type LiveRoom = { room_id: string, public: boolean, title: string, capacity: number, members: number, phase: LiveRoomPhase, host_nickname: string, };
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
export type AdminErrorCode = "invalid" | "unauthenticated" | "forbidden" | "reauth_required" | "not_found" | "conflict" | "last_owner" | "limit_reached" | "invitation_invalid" | "passkey_rejected" | "rate_limited" | "quarantined" | "live_unavailable" | "unavailable";
export type AdminErrorView = { error: AdminErrorCode, };
export const AUDIT_ACTIONS: readonly AuditAction[] = ["login.succeeded", "login.denied", "login.ended", "reauth.succeeded", "reauth.denied", "request.denied", "operator.enrolled", "operator.invited", "operator.role_changed", "operator.disabled", "passkey.added", "passkey.removed", "session.revoked", "account.viewed", "match.viewed"];
export const REQUEST_HEADER = "x-liar-admin";
export const BACKGROUND_HEADER = "x-liar-admin-background";
