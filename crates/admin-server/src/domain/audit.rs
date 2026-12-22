pub use liar_admin_protocol::AuditAction;
use liar_admin_protocol::AuditOutcome;
use liar_ops_protocol::Role;
use serde_json::{Map, Value, json};
use uuid::Uuid;

/// References are internal identifiers only; free text and personal data have no field here.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AuditTarget {
    Operator(Uuid),
    Invitation(Uuid),
    Passkey(Uuid),
    Session(Uuid),
    Account(Uuid),
    Match(Uuid),
    Permission(&'static str),
}
impl AuditTarget {
    pub fn parts(&self) -> (&'static str, String) {
        match self {
            Self::Operator(id) => ("operator", id.to_string()),
            Self::Invitation(id) => ("invitation", id.to_string()),
            Self::Passkey(id) => ("passkey", id.to_string()),
            Self::Session(id) => ("session", id.to_string()),
            Self::Account(id) => ("account", id.to_string()),
            Self::Match(id) => ("match", id.to_string()),
            Self::Permission(name) => ("permission", (*name).into()),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AuditDetail {
    None,
    Role(Role),
    RoleChange { from: Role, to: Role },
}
impl AuditDetail {
    pub fn json(self) -> Value {
        match self {
            Self::None => Value::Object(Map::new()),
            Self::Role(role) => json!({"role": role}),
            Self::RoleChange { from, to } => json!({"from": from, "to": to}),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AuditRecord {
    pub request_id: Uuid,
    pub operator_id: Option<Uuid>,
    pub action: AuditAction,
    pub target: Option<AuditTarget>,
    pub outcome: AuditOutcome,
    pub reason: Option<&'static str>,
    pub detail: AuditDetail,
}
impl AuditRecord {
    pub fn succeeded(request_id: Uuid, operator_id: Uuid, action: AuditAction) -> Self {
        Self {
            request_id,
            operator_id: Some(operator_id),
            action,
            target: None,
            outcome: AuditOutcome::Succeeded,
            reason: None,
            detail: AuditDetail::None,
        }
    }
    pub fn denied(
        request_id: Uuid,
        operator_id: Option<Uuid>,
        action: AuditAction,
        reason: &'static str,
    ) -> Self {
        Self {
            request_id,
            operator_id,
            action,
            target: None,
            outcome: AuditOutcome::Denied,
            reason: Some(reason),
            detail: AuditDetail::None,
        }
    }
    pub fn on(mut self, target: AuditTarget) -> Self {
        self.target = Some(target);
        self
    }
    pub fn with(mut self, detail: AuditDetail) -> Self {
        self.detail = detail;
        self
    }
}
