//! Rules the console applies before it sends a command to the game server.
use super::{AuditAction, AuditTarget, same_name};
use liar_admin_protocol::{
    AccountSummary, SanctionKind, SanctionState,
    commands::{ActionReason, OpsCommand, ReversalReason, SanctionDuration},
};
use liar_ops_protocol::{Permission, Role};
use serde::Deserialize;
use uuid::Uuid;

/// A sanction as the read view holds it; operators are named later from the operator list.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct SanctionRow {
    pub id: Uuid,
    pub account_id: Uuid,
    pub kind: SanctionKind,
    pub reason: ActionReason,
    pub starts_at: i64,
    pub ends_at: Option<i64>,
    pub lifted_at: Option<i64>,
    pub lift_reason: Option<ReversalReason>,
    pub issued_by: Option<Uuid>,
    pub lifted_by: Option<Uuid>,
}
impl SanctionRow {
    /// Only the owner may lift a measure without an end.
    pub fn permanent(&self) -> bool {
        self.kind != SanctionKind::NicknameReset && self.ends_at.is_none()
    }

    pub fn state(&self, now: i64) -> SanctionState {
        if self.lifted_at.is_some() {
            SanctionState::Lifted
        } else if self.kind == SanctionKind::NicknameReset {
            SanctionState::Applied
        } else if self.ends_at.is_some_and(|end| end <= now) {
            SanctionState::Ended
        } else {
            SanctionState::Active
        }
    }
}

/// What has to be read before a command can be judged.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Prerequisite {
    Nothing,
    /// A measure without an end names its target again, so the target is read first.
    Account(Uuid),
    /// Lifting needs to know whether the measure has an end.
    Sanction(Uuid),
}

pub fn prerequisite(command: &OpsCommand) -> Prerequisite {
    match *command {
        OpsCommand::AccountSuspend {
            account_id,
            duration: SanctionDuration::Permanent,
            ..
        }
        | OpsCommand::AccountExcludeRanking {
            account_id,
            duration: SanctionDuration::Permanent,
            ..
        } => Prerequisite::Account(account_id),
        OpsCommand::SanctionLift { sanction_id, .. } => Prerequisite::Sanction(sanction_id),
        _ => Prerequisite::Nothing,
    }
}

/// The same line the game server draws with `required_role`, which cannot see a lift's target.
pub fn command_permission(command: &OpsCommand, lifting_permanent: bool) -> Permission {
    if lifting_permanent || command.required_role() == Role::Owner {
        Permission::IssuePermanentSanctions
    } else {
        Permission::IssueSanctions
    }
}

/// The current nickname, or the last six characters of the ID of an account without one.
pub fn confirms(typed: &str, account: &AccountSummary) -> bool {
    match &account.nickname {
        Some(nickname) => same_name(typed, nickname),
        None => {
            let id = account.id.hyphenated().to_string();
            let tail = &id[id.len() - 6..];
            typed.len() <= 64 && typed.trim().eq_ignore_ascii_case(tail)
        }
    }
}

/// How a command appears in the audit log.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Audited {
    pub action: AuditAction,
    pub target: AuditTarget,
    pub reason: &'static str,
    pub duration: Option<SanctionDuration>,
}
impl Audited {
    /// None for notice, maintenance and switch commands: the console does not send them yet
    /// (#300), so they have no audit shape and are refused before anything is written.
    pub fn of(command: &OpsCommand) -> Option<Self> {
        let (action, target, reason, duration) = match *command {
            OpsCommand::AccountResetNickname { account_id, reason } => (
                AuditAction::NicknameReset,
                AuditTarget::Account(account_id),
                reason.as_str(),
                None,
            ),
            OpsCommand::AccountSuspend {
                account_id,
                duration,
                reason,
            } => (
                AuditAction::AccountSuspended,
                AuditTarget::Account(account_id),
                reason.as_str(),
                Some(duration),
            ),
            OpsCommand::AccountExcludeRanking {
                account_id,
                duration,
                reason,
            } => (
                AuditAction::RankingExcluded,
                AuditTarget::Account(account_id),
                reason.as_str(),
                Some(duration),
            ),
            OpsCommand::SanctionLift {
                sanction_id,
                reason,
            } => (
                AuditAction::SanctionLifted,
                AuditTarget::Sanction(sanction_id),
                reason.as_str(),
                None,
            ),
            OpsCommand::DailyInvalidate {
                completion_id,
                reason,
            } => (
                AuditAction::DailyInvalidated,
                AuditTarget::DailyRecord(completion_id),
                reason.as_str(),
                None,
            ),
            OpsCommand::DailyRestore {
                completion_id,
                reason,
            } => (
                AuditAction::DailyRestored,
                AuditTarget::DailyRecord(completion_id),
                reason.as_str(),
                None,
            ),
            OpsCommand::NoticePublish { .. }
            | OpsCommand::NoticeWithdraw { .. }
            | OpsCommand::MaintenanceSchedule { .. }
            | OpsCommand::MaintenanceCancel { .. }
            | OpsCommand::MaintenanceEndNow { .. }
            | OpsCommand::SwitchSet { .. } => return None,
        };
        Some(Self {
            action,
            target,
            reason,
            duration,
        })
    }
}
