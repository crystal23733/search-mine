//! Rules the console applies before it sends a command to the game server.
use super::{AuditAction, AuditTarget, same_name};
use liar_admin_protocol::{
    AccountSummary, SanctionKind, SanctionState,
    commands::{ActionReason, OpsCommand, ReversalReason, SanctionDuration},
};
use liar_ops_protocol::{
    Permission, Role,
    commands::{CommandFamily, ReportResolution},
    service::{NoticeText, ServiceReason},
};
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
    /// Voiding a match names it again by the end of its ID; nothing has to be read.
    MatchTail(Uuid),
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
        OpsCommand::MatchVoid { match_id, .. } => Prerequisite::MatchTail(match_id),
        _ => Prerequisite::Nothing,
    }
}

/// The same line the game server draws with `required_role`, which cannot see a lift's target.
pub fn command_permission(command: &OpsCommand, lifting_permanent: bool) -> Permission {
    let owner = command.required_role() == Role::Owner;
    if matches!(command, OpsCommand::MatchVoid { .. }) {
        return Permission::VoidMatches;
    }
    match command.family() {
        CommandFamily::Operations if owner => Permission::ManageService,
        CommandFamily::Operations => Permission::ManageNotices,
        CommandFamily::Sanctions if owner || lifting_permanent => {
            Permission::IssuePermanentSanctions
        }
        CommandFamily::Sanctions => Permission::IssueSanctions,
    }
}

/// What a request is admitted with before its target is read; lifting may need more later.
pub fn entry_permission(command: &OpsCommand) -> Permission {
    command_permission(command, false)
}

/// The current nickname, or the last six characters of the ID of an account without one.
pub fn confirms(typed: &str, account: &AccountSummary) -> bool {
    match &account.nickname {
        Some(nickname) => same_name(typed, nickname),
        None => tail_matches(typed, account.id),
    }
}

/// The last six characters of an ID, as the console highlights them; case does not matter.
pub fn tail_matches(typed: &str, id: Uuid) -> bool {
    let id = id.hyphenated().to_string();
    let tail = &id[id.len() - 6..];
    typed.len() <= 64 && typed.trim().eq_ignore_ascii_case(tail)
}

/// What has to be typed again before a command is sent.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Retype {
    Account(AccountSummary),
    MatchTail(Uuid),
}
impl Retype {
    pub fn confirms(&self, typed: &str) -> bool {
        match self {
            Self::Account(account) => confirms(typed, account),
            Self::MatchTail(id) => tail_matches(typed, *id),
        }
    }
}

/// How a command appears in the audit log. `facts` are short values for the requested row;
/// notice texts stay in the game's own tables and are not copied here.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Audited {
    pub action: AuditAction,
    pub target: AuditTarget,
    pub reason: &'static str,
    pub facts: Vec<(&'static str, String)>,
}
impl Audited {
    pub fn of(command: &OpsCommand) -> Self {
        let duration =
            |duration: SanctionDuration| vec![("duration", duration.as_str().to_owned())];
        let (action, target, reason, facts) = match command {
            OpsCommand::AccountResetNickname { account_id, reason } => (
                AuditAction::NicknameReset,
                AuditTarget::Account(*account_id),
                reason.as_str(),
                Vec::new(),
            ),
            OpsCommand::AccountSuspend {
                account_id,
                duration: length,
                reason,
            } => (
                AuditAction::AccountSuspended,
                AuditTarget::Account(*account_id),
                reason.as_str(),
                duration(*length),
            ),
            OpsCommand::AccountExcludeRanking {
                account_id,
                duration: length,
                reason,
            } => (
                AuditAction::RankingExcluded,
                AuditTarget::Account(*account_id),
                reason.as_str(),
                duration(*length),
            ),
            OpsCommand::SanctionLift {
                sanction_id,
                reason,
            } => (
                AuditAction::SanctionLifted,
                AuditTarget::Sanction(*sanction_id),
                reason.as_str(),
                Vec::new(),
            ),
            OpsCommand::DailyInvalidate {
                completion_id,
                reason,
            } => (
                AuditAction::DailyInvalidated,
                AuditTarget::DailyRecord(*completion_id),
                reason.as_str(),
                Vec::new(),
            ),
            OpsCommand::DailyRestore {
                completion_id,
                reason,
            } => (
                AuditAction::DailyRestored,
                AuditTarget::DailyRecord(*completion_id),
                reason.as_str(),
                Vec::new(),
            ),
            OpsCommand::NoticePublish {
                notice_id,
                notice_kind,
                starts_at,
                ends_at,
                texts,
                reason,
            } => {
                let mut facts = vec![("notice_kind", notice_kind.as_str().to_owned())];
                facts.extend(starts_at.map(|at| ("starts_at", at.to_string())));
                facts.push(("ends_at", ends_at.to_string()));
                facts.push(("locales", locales(texts)));
                (
                    AuditAction::NoticePublished,
                    AuditTarget::Notice(*notice_id),
                    reason.as_str(),
                    facts,
                )
            }
            OpsCommand::NoticeWithdraw { notice_id, reason } => service(
                AuditAction::NoticeWithdrawn,
                AuditTarget::Notice(*notice_id),
                *reason,
            ),
            OpsCommand::MaintenanceSchedule {
                window_id,
                starts_at,
                ends_at,
                texts,
                reason,
            } => (
                AuditAction::MaintenanceScheduled,
                AuditTarget::MaintenanceWindow(*window_id),
                reason.as_str(),
                vec![
                    ("starts_at", starts_at.to_string()),
                    ("ends_at", ends_at.to_string()),
                    ("locales", locales(texts)),
                ],
            ),
            OpsCommand::MaintenanceCancel { window_id, reason } => service(
                AuditAction::MaintenanceCancelled,
                AuditTarget::MaintenanceWindow(*window_id),
                *reason,
            ),
            OpsCommand::MaintenanceEndNow { window_id, reason } => service(
                AuditAction::MaintenanceEnded,
                AuditTarget::MaintenanceWindow(*window_id),
                *reason,
            ),
            OpsCommand::SwitchSet {
                key,
                enabled,
                revision,
                reason,
            } => (
                AuditAction::SwitchChanged,
                AuditTarget::Switch(*key),
                reason.as_str(),
                vec![
                    ("enabled", enabled.to_string()),
                    ("revision", revision.to_string()),
                ],
            ),
            OpsCommand::ReportResolve {
                report_id,
                resolution,
            } => {
                let mut facts = Vec::new();
                match resolution {
                    ReportResolution::Dismissed { .. } => {
                        facts.push(("outcome", "dismissed".to_owned()));
                    }
                    ReportResolution::Actioned { sanction_id, .. } => {
                        facts.push(("outcome", "actioned".to_owned()));
                        facts.extend(sanction_id.map(|id| ("sanction_id", id.to_string())));
                    }
                }
                (
                    AuditAction::ReportResolved,
                    AuditTarget::Report(*report_id),
                    resolution.reason(),
                    facts,
                )
            }
            OpsCommand::RoomClose { room_id, reason } => (
                AuditAction::RoomClosed,
                AuditTarget::Room(*room_id),
                reason.as_str(),
                Vec::new(),
            ),
            OpsCommand::RoomResetName { room_id, reason } => (
                AuditAction::RoomNameReset,
                AuditTarget::Room(*room_id),
                reason.as_str(),
                Vec::new(),
            ),
            OpsCommand::MatchVoid { match_id, reason } => (
                AuditAction::MatchVoided,
                AuditTarget::Match(*match_id),
                reason.as_str(),
                Vec::new(),
            ),
        };
        Self {
            action,
            target,
            reason,
            facts,
        }
    }
}

fn service(
    action: AuditAction,
    target: AuditTarget,
    reason: ServiceReason,
) -> (
    AuditAction,
    AuditTarget,
    &'static str,
    Vec<(&'static str, String)>,
) {
    (action, target, reason.as_str(), Vec::new())
}

/// The languages a notice was written in, as sent.
fn locales(texts: &[NoticeText]) -> String {
    texts
        .iter()
        .map(|text| text.locale.as_str())
        .collect::<Vec<_>>()
        .join(",")
}
