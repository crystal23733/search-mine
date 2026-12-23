pub use liar_admin_protocol::AuditAction;
use liar_admin_protocol::{AuditOutcome, commands::CommandResult};
use liar_ops_protocol::{Role, service::SwitchKey};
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
    Sanction(Uuid),
    DailyRecord(Uuid),
    Notice(Uuid),
    MaintenanceWindow(Uuid),
    Switch(SwitchKey),
    Report(Uuid),
    Room(Uuid),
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
            Self::Sanction(id) => ("sanction", id.to_string()),
            Self::DailyRecord(id) => ("daily_record", id.to_string()),
            Self::Notice(id) => ("notice", id.to_string()),
            Self::MaintenanceWindow(id) => ("maintenance_window", id.to_string()),
            Self::Switch(key) => ("switch", key.as_str().into()),
            Self::Report(id) => ("report", id.to_string()),
            Self::Room(id) => ("room", id.to_string()),
            Self::Permission(name) => ("permission", (*name).into()),
        }
    }

    /// The target of a stored command row; anything else is not a command's.
    pub fn command(kind: &str, reference: &str) -> Option<Self> {
        if kind == "switch" {
            return SwitchKey::parse(reference).map(Self::Switch);
        }
        let id = Uuid::try_parse(reference).ok()?;
        match kind {
            "account" => Some(Self::Account(id)),
            "sanction" => Some(Self::Sanction(id)),
            "daily_record" => Some(Self::DailyRecord(id)),
            "notice" => Some(Self::Notice(id)),
            "maintenance_window" => Some(Self::MaintenanceWindow(id)),
            "report" => Some(Self::Report(id)),
            "room" => Some(Self::Room(id)),
            "match" => Some(Self::Match(id)),
            _ => None,
        }
    }
}

/// Every value is a short string, so the console can show any detail as text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AuditDetail {
    None,
    Role(Role),
    RoleChange {
        from: Role,
        to: Role,
    },
    /// The memo is the operator's own note, kept only here.
    Command {
        facts: Vec<(&'static str, String)>,
        memo: Option<String>,
    },
    Receipt {
        result: CommandResult,
        result_ref: Option<Uuid>,
    },
}
impl AuditDetail {
    pub fn json(&self) -> Value {
        match self {
            Self::None => Value::Object(Map::new()),
            Self::Role(role) => json!({"role": role}),
            Self::RoleChange { from, to } => json!({"from": from, "to": to}),
            Self::Command { facts, memo } => {
                let mut detail = Map::new();
                for (name, value) in facts {
                    detail.insert((*name).into(), value.as_str().into());
                }
                if let Some(memo) = memo {
                    detail.insert("memo".into(), memo.as_str().into());
                }
                Value::Object(detail)
            }
            Self::Receipt { result, result_ref } => {
                let mut detail = Map::new();
                detail.insert("result".into(), result.as_str().into());
                if let Some(id) = result_ref {
                    detail.insert("result_ref".into(), id.to_string().into());
                }
                Value::Object(detail)
            }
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
    /// Ties the rows of one console command together and to the game server's receipt.
    pub command_key: Option<Uuid>,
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
            command_key: None,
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
            command_key: None,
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
    pub fn keyed(mut self, command_key: Uuid) -> Self {
        self.command_key = Some(command_key);
        self
    }

    /// Written before the command leaves; without it, nothing is sent.
    pub fn requested(
        request_id: Uuid,
        operator_id: Uuid,
        command_key: Uuid,
        audited: &super::Audited,
        memo: Option<String>,
    ) -> Self {
        Self {
            request_id,
            operator_id: Some(operator_id),
            action: audited.action,
            target: Some(audited.target.clone()),
            outcome: AuditOutcome::Requested,
            reason: Some(audited.reason),
            detail: AuditDetail::Command {
                facts: audited.facts.clone(),
                memo,
            },
            command_key: Some(command_key),
        }
    }

    /// The result row of a requested command: same request, operator, action, target and key.
    pub fn settle(
        &self,
        outcome: AuditOutcome,
        reason: Option<&'static str>,
        detail: AuditDetail,
    ) -> Self {
        Self {
            outcome,
            reason,
            detail,
            ..self.clone()
        }
    }
}
