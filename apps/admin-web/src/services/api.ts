import type {
  AddPasskey,
  AdminErrorCode,
  AuditAction,
  AuditOutcome,
  AuditPage,
  AuthorizationView,
  ChangeRole,
  EnrollOperator,
  EntryView,
  InvitationView,
  OperatorView,
  OwnSessionView,
  PasskeyView,
  Role,
  SessionView,
} from "@liar/admin-protocol";

/** A refusal the server explained with one of its codes. */
export class AdminFailure extends Error {
  constructor(readonly code: AdminErrorCode) {
    super(code);
  }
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
  startSignIn(): Promise<AuthorizationView>;
  redeemInvitation(code: string): Promise<AuthorizationView>;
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
  invite(role: Role): Promise<InvitationView>;
  changeRole(id: string, input: ChangeRole): Promise<void>;
  disable(id: string, revision: number): Promise<void>;
}
export interface AuditApi {
  audit(filter: AuditFilter): Promise<AuditPage>;
}
export type AdminApi = SignInApi & AccountApi & OperatorsApi & AuditApi;
