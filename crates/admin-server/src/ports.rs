//! Boundaries the operator use cases depend on. Adapters live in `infra`.
use crate::domain::{AdminError, AuditRecord, SessionTimes, SubjectDigest};
use liar_admin_protocol::{
    AuditEventView, AuditOutcome, OperatorView, OwnSessionView, PasskeyView,
};
use liar_ops_protocol::Role;
use serde_json::Value;
use std::{future::Future, pin::Pin};
use uuid::Uuid;
use zeroize::Zeroizing;

pub type PortFuture<'a, T> = Pin<Box<dyn Future<Output = Result<T, AdminError>> + Send + 'a>>;
pub type Hash = [u8; 32];

pub trait Clock: Send + Sync {
    fn now(&self) -> i64;
}

/// Identity provider restricted to the `openid` scope.
pub trait OidcVerifier: Send + Sync {
    fn authorization_url(&self, state: &str, nonce: &str, challenge: &str) -> String;
    /// Returns the verified subject. `Forbidden` means the proof was wrong, `Unavailable` that
    /// the provider could not be reached.
    fn verify<'a>(
        &'a self,
        code: &'a str,
        verifier: &'a str,
        nonce: &'a str,
        now: i64,
    ) -> PortFuture<'a, Zeroizing<String>>;
}

pub struct Challenge {
    /// Sent to the browser.
    pub options: Value,
    /// Kept on the server and usable once.
    pub state: Value,
}
pub struct Credential {
    pub id: Vec<u8>,
    pub record: Value,
}

/// Every ceremony requires user verification (biometrics or a device PIN).
pub trait PasskeyVerifier: Send + Sync {
    fn start_registration(
        &self,
        operator: Uuid,
        name: &str,
        existing: &[Value],
    ) -> Result<Challenge, AdminError>;
    fn finish_registration(&self, state: Value, response: Value) -> Result<Credential, AdminError>;
    fn start_assertion(&self, credentials: &[Value]) -> Result<Challenge, AdminError>;
    fn finish_assertion(&self, state: Value, response: Value) -> Result<Credential, AdminError>;
}

/// Correlates the audit rows of one HTTP request.
#[derive(Clone, Copy)]
pub struct At {
    pub request_id: Uuid,
    pub now: i64,
}

pub struct NewFlow {
    pub id: Uuid,
    pub browser: Hash,
    pub state: Hash,
    pub invitation: Option<Hash>,
}
#[derive(Clone, Copy)]
pub struct ClaimedFlow {
    pub id: Uuid,
    pub invitation: Option<Uuid>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Admission {
    Assert,
    Register,
    Refused,
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum FlowStage {
    Register,
    Assert,
}
pub struct PasskeyFlow {
    pub id: Uuid,
    /// The signing-in operator, or none while enrolling.
    pub operator: Option<Uuid>,
    pub credentials: Vec<Value>,
}
pub struct NewSession {
    pub id: Uuid,
    pub token: Hash,
    pub times: SessionTimes,
}
pub struct Enrollment {
    pub flow: Uuid,
    pub display_name: String,
    pub passkey_label: String,
    pub credential: Credential,
    pub session: NewSession,
}

pub trait SignInStore: Send + Sync {
    /// `InvitationInvalid` when an invitation is given but cannot be used right now.
    fn start_flow(&self, flow: NewFlow, now: i64) -> PortFuture<'_, ()>;
    /// Uses up the state value, so a callback can be processed once.
    fn claim_flow(
        &self,
        browser: Hash,
        state: Hash,
        now: i64,
    ) -> PortFuture<'_, Option<ClaimedFlow>>;
    /// Decides who may continue to the passkey step and audits refusals.
    fn admit(
        &self,
        flow: ClaimedFlow,
        digests: Vec<SubjectDigest>,
        at: At,
    ) -> PortFuture<'_, Admission>;
    fn abandon_flow(&self, flow: Uuid) -> PortFuture<'_, ()>;
    fn passkey_flow(
        &self,
        browser: Hash,
        stage: FlowStage,
        now: i64,
    ) -> PortFuture<'_, PasskeyFlow>;
    fn save_flow_state(&self, flow: Uuid, state: Value) -> PortFuture<'_, ()>;
    fn take_flow_state(
        &self,
        browser: Hash,
        stage: FlowStage,
        now: i64,
    ) -> PortFuture<'_, (PasskeyFlow, Value)>;
    fn sign_in(
        &self,
        flow: Uuid,
        credential: Credential,
        session: NewSession,
        at: At,
    ) -> PortFuture<'_, ()>;
    fn enroll(&self, enrollment: Enrollment, at: At) -> PortFuture<'_, ()>;
}

#[derive(Clone, Debug)]
pub struct CurrentSession {
    pub id: Uuid,
    pub operator_id: Uuid,
    pub display_name: String,
    pub role: Role,
    pub times: SessionTimes,
    pub last_reauth_at: Option<i64>,
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Ceremony {
    Reauth,
    PasskeyAdd,
}

pub trait SessionStore: Send + Sync {
    /// `extend` is false for automatic refreshes, which must not postpone the idle limit.
    fn resolve(
        &self,
        token: Hash,
        now: i64,
        extend: bool,
    ) -> PortFuture<'_, Option<CurrentSession>>;
    fn sessions(&self, session: &CurrentSession, now: i64) -> PortFuture<'_, Vec<OwnSessionView>>;
    /// Revokes one of the operator's own sessions; revoking the current one is a sign-out.
    fn revoke(&self, session: &CurrentSession, target: Uuid, at: At) -> PortFuture<'_, ()>;
    fn begin_ceremony(
        &self,
        session: Uuid,
        kind: Ceremony,
        state: Value,
        now: i64,
    ) -> PortFuture<'_, ()>;
    fn take_ceremony(&self, session: Uuid, kind: Ceremony, now: i64) -> PortFuture<'_, Value>;
    fn reauthenticate(
        &self,
        session: &CurrentSession,
        credential: Credential,
        at: At,
    ) -> PortFuture<'_, ()>;
}

pub trait PasskeyStore: Send + Sync {
    fn passkeys(&self, operator: Uuid) -> PortFuture<'_, Vec<PasskeyView>>;
    fn credentials(&self, operator: Uuid) -> PortFuture<'_, Vec<Value>>;
    fn add_passkey(
        &self,
        operator: Uuid,
        label: String,
        credential: Credential,
        at: At,
    ) -> PortFuture<'_, ()>;
    fn remove_passkey(&self, operator: Uuid, passkey: Uuid, at: At) -> PortFuture<'_, ()>;
}

pub trait OperatorStore: Send + Sync {
    fn operators(&self) -> PortFuture<'_, Vec<OperatorView>>;
    fn invite(&self, actor: Uuid, code: Hash, role: Role, at: At) -> PortFuture<'_, i64>;
    fn change_role(
        &self,
        actor: Uuid,
        target: Uuid,
        role: Role,
        revision: i64,
        at: At,
    ) -> PortFuture<'_, ()>;
    fn disable(&self, actor: Uuid, target: Uuid, revision: i64, at: At) -> PortFuture<'_, ()>;
    /// Host-only path to the first owner. `Conflict` once an active owner exists.
    fn bootstrap(&self, code: Hash, now: i64) -> PortFuture<'_, i64>;
}

#[derive(Clone, Default)]
pub struct AuditQuery {
    pub before: Option<Uuid>,
    pub operator: Option<Uuid>,
    pub action: Option<String>,
    pub outcome: Option<AuditOutcome>,
    pub from: Option<i64>,
    pub until: Option<i64>,
}
pub trait AuditStore: Send + Sync {
    fn append(&self, record: AuditRecord, now: i64) -> PortFuture<'_, ()>;
    /// Newest first, at most `limit` rows.
    fn page(&self, query: AuditQuery, limit: i64) -> PortFuture<'_, Vec<AuditEventView>>;
}

pub trait Readiness: Send + Sync {
    fn ready(&self) -> PortFuture<'_, ()>;
}

pub trait Store:
    SignInStore + SessionStore + PasskeyStore + OperatorStore + AuditStore + Readiness
{
}
impl<T: SignInStore + SessionStore + PasskeyStore + OperatorStore + AuditStore + Readiness> Store
    for T
{
}
