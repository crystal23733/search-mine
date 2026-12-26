import type {
  AccountDetail,
  ActionReason,
  AddPasskey,
  AdminErrorCode,
  AuditAction,
  AuditOutcome,
  AuditPage,
  AuditReconciliation,
  ChangeRole,
  CommandOutcome,
  CommandSubmission,
  DailyDay,
  DailyRecord,
  DashboardView,
  EnrollOperator,
  EntryView,
  InvitationView,
  JobsView,
  LiveMatchesView,
  LiveRooms,
  MatchDetail,
  OperatorView,
  OwnSessionView,
  PasskeyView,
  ReportQueue,
  ReportSummary,
  Role,
  SearchResults,
  ServiceView,
  SessionView,
} from "@liar/admin-protocol";

/** A refusal the server explained with one of its codes. */
export class AdminFailure extends Error {
  constructor(readonly code: AdminErrorCode) {
    super(code);
  }
}

/** Open reports when `status` is left out. */
export interface ReportsQuery {
  status?: "actioned" | "dismissed" | "all";
  reason?: ActionReason;
  after?: string;
}

export interface AuditFilter {
  operator?: string;
  action?: AuditAction;
  outcome?: AuditOutcome;
  from?: number;
  until?: number;
  before?: string;
}

export interface SignInApi {
  entry(): Promise<EntryView>;
  /** Opens an enrollment bound to this browser. */
  redeemInvitation(code: string): Promise<void>;
  assertionOptions(): Promise<unknown>;
  signIn(credential: unknown): Promise<void>;
  enrollmentOptions(displayName: string): Promise<unknown>;
  enroll(input: EnrollOperator): Promise<void>;
}
export interface AccountApi {
  /** A background read never extends the idle limit. */
  session(background?: boolean): Promise<SessionView>;
  signOut(): Promise<void>;
  reauthOptions(): Promise<unknown>;
  reauthenticate(credential: unknown): Promise<void>;
  passkeys(): Promise<PasskeyView[]>;
  passkeyOptions(): Promise<unknown>;
  addPasskey(input: AddPasskey): Promise<void>;
  removePasskey(id: string): Promise<void>;
  sessions(): Promise<OwnSessionView[]>;
  revokeSession(id: string): Promise<void>;
}
export interface OperatorsApi {
  operators(): Promise<OperatorView[]>;
  /** `returning` names the disabled operator the invitation brings back. */
  invite(role: Role, returning?: string): Promise<InvitationView>;
  changeRole(id: string, input: ChangeRole): Promise<void>;
  disable(id: string, revision: number): Promise<void>;
}
export interface AuditApi {
  audit(filter: AuditFilter): Promise<AuditPage>;
  /** The week's applied commands matched with their succeeded audits (owner). */
  reconciliation(): Promise<AuditReconciliation>;
}
/** Reads of the game: `background` marks the automatic refresh, which never extends the idle limit. */
export interface ReadsApi {
  dashboard(background?: boolean): Promise<DashboardView>;
  jobs(): Promise<JobsView>;
  search(query: string, after?: string): Promise<SearchResults>;
  reports(query: ReportsQuery): Promise<ReportQueue>;
  /** The queue's counts alone, for the menu badge. */
  reportSummary(background?: boolean): Promise<ReportSummary>;
  account(id: string): Promise<AccountDetail>;
  matchDetail(id: string): Promise<MatchDetail>;
  dailies(): Promise<DailyDay[]>;
  dailyRecords(id: string): Promise<DailyRecord[]>;
  liveRooms(cursor?: string, background?: boolean): Promise<LiveRooms>;
  liveMatches(cursor?: string, background?: boolean): Promise<LiveMatchesView>;
  /** Notices, maintenance windows and switches, with the game server's admission state. */
  service(background?: boolean): Promise<ServiceView>;
}
/** Changes in the game. Never sent twice on its own: the operator decides to try again. */
export interface CommandsApi {
  command(submission: CommandSubmission): Promise<CommandOutcome>;
}
export type AdminApi = SignInApi &
  AccountApi &
  OperatorsApi &
  AuditApi &
  ReadsApi &
  CommandsApi;
