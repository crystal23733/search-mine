//! Commands operators send to the game server. Only codes travel: no free text, no memo.
//! The role each command needs is decided here, so both processes check the same rule.
use crate::{
    Role,
    service::{
        NoticeKind, NoticeText, ServiceReason, SwitchKey, maintenance_span, notice_span,
        notice_texts,
    },
};
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use uuid::Uuid;

pub const COMMANDS_PATH: &str = "/ops/v1/commands";
/// The route the game server serves receipts on.
pub const RECEIPT_ROUTE: &str = "/ops/v1/commands/{command_key}";

pub fn receipt_path(command_key: Uuid) -> String {
    format!("{COMMANDS_PATH}/{command_key}")
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub enum SanctionDuration {
    #[serde(rename = "1d")]
    Days1,
    #[serde(rename = "3d")]
    Days3,
    #[serde(rename = "7d")]
    Days7,
    #[serde(rename = "30d")]
    Days30,
    #[serde(rename = "permanent")]
    Permanent,
}
impl SanctionDuration {
    pub const ALL: [Self; 5] = [
        Self::Days1,
        Self::Days3,
        Self::Days7,
        Self::Days30,
        Self::Permanent,
    ];
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Days1 => "1d",
            Self::Days3 => "3d",
            Self::Days7 => "7d",
            Self::Days30 => "30d",
            Self::Permanent => "permanent",
        }
    }
    /// None for a measure without an end.
    pub const fn days(self) -> Option<u32> {
        match self {
            Self::Days1 => Some(1),
            Self::Days3 => Some(3),
            Self::Days7 => Some(7),
            Self::Days30 => Some(30),
            Self::Permanent => None,
        }
    }
}

/// Why a measure was taken; players see these codes translated, never an operator's words.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum ActionReason {
    OffensiveNickname,
    OffensiveRoomName,
    AbusivePlay,
    CheatingSuspected,
}
impl ActionReason {
    pub const ALL: [Self; 4] = [
        Self::OffensiveNickname,
        Self::OffensiveRoomName,
        Self::AbusivePlay,
        Self::CheatingSuspected,
    ];
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::OffensiveNickname => "offensive_nickname",
            Self::OffensiveRoomName => "offensive_room_name",
            Self::AbusivePlay => "abusive_play",
            Self::CheatingSuspected => "cheating_suspected",
        }
    }
}

/// Why a measure was undone.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum ReversalReason {
    IssuedInError,
    AppealAccepted,
    EarlyRelease,
}
impl ReversalReason {
    pub const ALL: [Self; 3] = [
        Self::IssuedInError,
        Self::AppealAccepted,
        Self::EarlyRelease,
    ];
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::IssuedInError => "issued_in_error",
            Self::AppealAccepted => "appeal_accepted",
            Self::EarlyRelease => "early_release",
        }
    }
}

/// Why a report was closed without a measure.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum DismissReason {
    NoViolation,
    InsufficientEvidence,
}
impl DismissReason {
    pub const ALL: [Self; 2] = [Self::NoViolation, Self::InsufficientEvidence];
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::NoViolation => "no_violation",
            Self::InsufficientEvidence => "insufficient_evidence",
        }
    }
}

/// Why an operator ended a match before its time. A void never names a winner.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum VoidReason {
    CheatingSuspected,
    AbusivePlay,
    /// The match could not go on, though the server had not failed.
    StuckMatch,
}
impl VoidReason {
    pub const ALL: [Self; 3] = [Self::CheatingSuspected, Self::AbusivePlay, Self::StuckMatch];
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::CheatingSuspected => "cheating_suspected",
            Self::AbusivePlay => "abusive_play",
            Self::StuckMatch => "stuck_match",
        }
    }
}

/// How an operator closed a report. A measure is made by its own command first; resolving
/// only links it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "outcome", rename_all = "snake_case", deny_unknown_fields)]
pub enum ReportResolution {
    Dismissed {
        reason: DismissReason,
    },
    /// `sanction_id` is None for a measure that is not a sanction, such as resetting a name.
    Actioned {
        reason: ActionReason,
        sanction_id: Option<Uuid>,
    },
}
impl ReportResolution {
    pub const fn reason(&self) -> &'static str {
        match self {
            Self::Dismissed { reason } => reason.as_str(),
            Self::Actioned { reason, .. } => reason.as_str(),
        }
    }
}

/// Which switch turns a command on: sanctions wait for the published policy, operations do not.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CommandFamily {
    Sanctions,
    Operations,
}

/// Travels between the two servers only; the console sends its own request to the operator
/// service.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum OpsCommand {
    AccountResetNickname {
        account_id: Uuid,
        reason: ActionReason,
    },
    AccountSuspend {
        account_id: Uuid,
        duration: SanctionDuration,
        reason: ActionReason,
    },
    AccountExcludeRanking {
        account_id: Uuid,
        duration: SanctionDuration,
        reason: ActionReason,
    },
    /// Lifting a permanent measure also needs an owner; that is known only once the row is read.
    SanctionLift {
        sanction_id: Uuid,
        reason: ReversalReason,
    },
    DailyInvalidate {
        completion_id: Uuid,
        reason: ActionReason,
    },
    DailyRestore {
        completion_id: Uuid,
        reason: ReversalReason,
    },
    /// `starts_at` None starts the notice when the server accepts it.
    NoticePublish {
        notice_id: Uuid,
        notice_kind: NoticeKind,
        starts_at: Option<i64>,
        ends_at: i64,
        texts: Vec<NoticeText>,
        reason: ServiceReason,
    },
    NoticeWithdraw {
        notice_id: Uuid,
        reason: ServiceReason,
    },
    /// Also makes a maintenance notice with the same id, shown until the window ends.
    MaintenanceSchedule {
        window_id: Uuid,
        starts_at: i64,
        ends_at: i64,
        texts: Vec<NoticeText>,
        reason: ServiceReason,
    },
    MaintenanceCancel {
        window_id: Uuid,
        reason: ServiceReason,
    },
    MaintenanceEndNow {
        window_id: Uuid,
        reason: ServiceReason,
    },
    /// `revision` is the one the operator read; another change in between is a conflict.
    SwitchSet {
        key: SwitchKey,
        enabled: bool,
        revision: i64,
        reason: ServiceReason,
    },
    ReportResolve {
        report_id: Uuid,
        resolution: ReportResolution,
    },
    /// A room without a round closes at once; one in a round closes after the round.
    RoomClose {
        room_id: Uuid,
        reason: ActionReason,
    },
    RoomResetName {
        room_id: Uuid,
        reason: ActionReason,
    },
    /// Ends a running match or multiplayer round as a server failure would: no winner, no
    /// places. Always by its whole id.
    MatchVoid {
        match_id: Uuid,
        reason: VoidReason,
    },
}
impl OpsCommand {
    pub const fn kind(&self) -> &'static str {
        match self {
            Self::AccountResetNickname { .. } => "account_reset_nickname",
            Self::AccountSuspend { .. } => "account_suspend",
            Self::AccountExcludeRanking { .. } => "account_exclude_ranking",
            Self::SanctionLift { .. } => "sanction_lift",
            Self::DailyInvalidate { .. } => "daily_invalidate",
            Self::DailyRestore { .. } => "daily_restore",
            Self::NoticePublish { .. } => "notice_publish",
            Self::NoticeWithdraw { .. } => "notice_withdraw",
            Self::MaintenanceSchedule { .. } => "maintenance_schedule",
            Self::MaintenanceCancel { .. } => "maintenance_cancel",
            Self::MaintenanceEndNow { .. } => "maintenance_end_now",
            Self::SwitchSet { .. } => "switch_set",
            Self::ReportResolve { .. } => "report_resolve",
            Self::RoomClose { .. } => "room_close",
            Self::RoomResetName { .. } => "room_reset_name",
            Self::MatchVoid { .. } => "match_void",
        }
    }
    pub const fn family(&self) -> CommandFamily {
        match self {
            Self::NoticePublish { .. }
            | Self::NoticeWithdraw { .. }
            | Self::MaintenanceSchedule { .. }
            | Self::MaintenanceCancel { .. }
            | Self::MaintenanceEndNow { .. }
            | Self::SwitchSet { .. } => CommandFamily::Operations,
            _ => CommandFamily::Sanctions,
        }
    }
    /// The id the command acts on; a switch is named by its key instead.
    pub const fn target(&self) -> Option<Uuid> {
        match *self {
            Self::AccountResetNickname { account_id, .. }
            | Self::AccountSuspend { account_id, .. }
            | Self::AccountExcludeRanking { account_id, .. } => Some(account_id),
            Self::SanctionLift { sanction_id, .. } => Some(sanction_id),
            Self::DailyInvalidate { completion_id, .. }
            | Self::DailyRestore { completion_id, .. } => Some(completion_id),
            Self::NoticePublish { notice_id, .. } | Self::NoticeWithdraw { notice_id, .. } => {
                Some(notice_id)
            }
            Self::MaintenanceSchedule { window_id, .. }
            | Self::MaintenanceCancel { window_id, .. }
            | Self::MaintenanceEndNow { window_id, .. } => Some(window_id),
            Self::SwitchSet { .. } => None,
            Self::ReportResolve { report_id, .. } => Some(report_id),
            Self::RoomClose { room_id, .. } | Self::RoomResetName { room_id, .. } => Some(room_id),
            Self::MatchVoid { match_id, .. } => Some(match_id),
        }
    }
    /// The command as it may be applied: ids present, texts normalized, times of the allowed
    /// shape. Comparing times with the clock is left to the server that applies it.
    pub fn checked(self) -> Option<Self> {
        if self.target().is_some_and(|target| target.is_nil()) {
            return None;
        }
        Some(match self {
            Self::NoticePublish {
                notice_id,
                notice_kind,
                starts_at,
                ends_at,
                texts,
                reason,
            } => {
                if !notice_span(starts_at, ends_at) {
                    return None;
                }
                Self::NoticePublish {
                    notice_id,
                    notice_kind,
                    starts_at,
                    ends_at,
                    texts: notice_texts(&texts).ok()?,
                    reason,
                }
            }
            Self::MaintenanceSchedule {
                window_id,
                starts_at,
                ends_at,
                texts,
                reason,
            } => {
                if !maintenance_span(starts_at, ends_at) {
                    return None;
                }
                Self::MaintenanceSchedule {
                    window_id,
                    starts_at,
                    ends_at,
                    texts: notice_texts(&texts).ok()?,
                    reason,
                }
            }
            Self::SwitchSet { revision, .. } if revision < 0 => return None,
            Self::ReportResolve {
                resolution:
                    ReportResolution::Actioned {
                        sanction_id: Some(sanction),
                        ..
                    },
                ..
            } if sanction.is_nil() => return None,
            other => other,
        })
    }
    pub const fn required_role(&self) -> Role {
        match self {
            Self::AccountSuspend {
                duration: SanctionDuration::Permanent,
                ..
            }
            | Self::AccountExcludeRanking {
                duration: SanctionDuration::Permanent,
                ..
            }
            | Self::MaintenanceSchedule { .. }
            | Self::MaintenanceCancel { .. }
            | Self::MaintenanceEndNow { .. }
            | Self::SwitchSet { .. }
            | Self::MatchVoid { .. } => Role::Owner,
            _ => Role::Moderator,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OpsActor {
    pub operator_id: Uuid,
    pub role: Role,
}

/// The signed body. Retrying the same `command_key` returns the first result.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CommandRequest {
    pub command_key: Uuid,
    pub actor: OpsActor,
    pub command: OpsCommand,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum CommandResult {
    Applied,
    /// The target was already in the state asked for.
    Unchanged,
    NotFound,
    /// Another notice, window or switch change came first; nothing was applied.
    Conflict,
}
impl CommandResult {
    pub const ALL: [Self; 4] = [
        Self::Applied,
        Self::Unchanged,
        Self::NotFound,
        Self::Conflict,
    ];
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Applied => "applied",
            Self::Unchanged => "unchanged",
            Self::NotFound => "not_found",
            Self::Conflict => "conflict",
        }
    }
    pub fn parse(value: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|result| result.as_str() == value)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct CommandReceipt {
    pub command_key: Uuid,
    pub kind: String,
    pub result: CommandResult,
    /// The sanction or daily completion the command acted on.
    pub result_ref: Option<Uuid>,
    #[ts(type = "number")]
    pub accepted_at: i64,
}
