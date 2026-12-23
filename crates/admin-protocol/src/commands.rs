//! What the console sends to change a player's standing or the service, and what it hears back.
pub use liar_ops_protocol::{
    commands::{
        ActionReason, CommandResult, DismissReason, OpsCommand, ReportResolution, ReversalReason,
        SanctionDuration, VoidReason,
    },
    service::{NoticeKind, NoticeText, ServiceReason, SwitchKey},
};
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use uuid::Uuid;

/// The TypeScript side of [`OpsCommand`], with the same JSON. The operator service reads the
/// command itself as an `OpsCommand`, which refuses unknown fields; this type only gives the
/// console its shape.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ConsoleCommand {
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
    /// The dialog makes `notice_id` once, so a resend after an edit cannot add a second notice.
    NoticePublish {
        notice_id: Uuid,
        notice_kind: NoticeKind,
        /// Null starts the notice when the game server accepts it.
        #[ts(type = "number | null")]
        starts_at: Option<i64>,
        #[ts(type = "number")]
        ends_at: i64,
        texts: Vec<NoticeText>,
        reason: ServiceReason,
    },
    NoticeWithdraw {
        notice_id: Uuid,
        reason: ServiceReason,
    },
    MaintenanceSchedule {
        window_id: Uuid,
        #[ts(type = "number")]
        starts_at: i64,
        #[ts(type = "number")]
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
    /// `revision` is the one the page read; a change in between makes the result `conflict`.
    SwitchSet {
        key: SwitchKey,
        enabled: bool,
        #[ts(type = "number")]
        revision: i64,
        reason: ServiceReason,
    },
    /// A measure is sent first by its own command; this links the sanction it made, if any.
    ReportResolve {
        report_id: Uuid,
        resolution: ReportResolution,
    },
    RoomClose {
        room_id: Uuid,
        reason: ActionReason,
    },
    RoomResetName {
        room_id: Uuid,
        reason: ActionReason,
    },
    /// Sent with the last six characters of `match_id` typed again as the confirmation.
    MatchVoid {
        match_id: Uuid,
        reason: VoidReason,
    },
}
impl From<ConsoleCommand> for OpsCommand {
    fn from(command: ConsoleCommand) -> Self {
        match command {
            ConsoleCommand::AccountResetNickname { account_id, reason } => {
                Self::AccountResetNickname { account_id, reason }
            }
            ConsoleCommand::AccountSuspend {
                account_id,
                duration,
                reason,
            } => Self::AccountSuspend {
                account_id,
                duration,
                reason,
            },
            ConsoleCommand::AccountExcludeRanking {
                account_id,
                duration,
                reason,
            } => Self::AccountExcludeRanking {
                account_id,
                duration,
                reason,
            },
            ConsoleCommand::SanctionLift {
                sanction_id,
                reason,
            } => Self::SanctionLift {
                sanction_id,
                reason,
            },
            ConsoleCommand::DailyInvalidate {
                completion_id,
                reason,
            } => Self::DailyInvalidate {
                completion_id,
                reason,
            },
            ConsoleCommand::DailyRestore {
                completion_id,
                reason,
            } => Self::DailyRestore {
                completion_id,
                reason,
            },
            ConsoleCommand::NoticePublish {
                notice_id,
                notice_kind,
                starts_at,
                ends_at,
                texts,
                reason,
            } => Self::NoticePublish {
                notice_id,
                notice_kind,
                starts_at,
                ends_at,
                texts,
                reason,
            },
            ConsoleCommand::NoticeWithdraw { notice_id, reason } => {
                Self::NoticeWithdraw { notice_id, reason }
            }
            ConsoleCommand::MaintenanceSchedule {
                window_id,
                starts_at,
                ends_at,
                texts,
                reason,
            } => Self::MaintenanceSchedule {
                window_id,
                starts_at,
                ends_at,
                texts,
                reason,
            },
            ConsoleCommand::MaintenanceCancel { window_id, reason } => {
                Self::MaintenanceCancel { window_id, reason }
            }
            ConsoleCommand::MaintenanceEndNow { window_id, reason } => {
                Self::MaintenanceEndNow { window_id, reason }
            }
            ConsoleCommand::SwitchSet {
                key,
                enabled,
                revision,
                reason,
            } => Self::SwitchSet {
                key,
                enabled,
                revision,
                reason,
            },
            ConsoleCommand::ReportResolve {
                report_id,
                resolution,
            } => Self::ReportResolve {
                report_id,
                resolution,
            },
            ConsoleCommand::RoomClose { room_id, reason } => Self::RoomClose { room_id, reason },
            ConsoleCommand::RoomResetName { room_id, reason } => {
                Self::RoomResetName { room_id, reason }
            }
            ConsoleCommand::MatchVoid { match_id, reason } => Self::MatchVoid { match_id, reason },
        }
    }
}

/// `command_key` stays the same while the console resends the same command. The memo is for
/// the audit log only; `confirmation` is the retyped target of a measure without an end, or
/// the last six characters of a voided match's ID.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct CommandSubmission {
    pub command_key: Uuid,
    #[ts(as = "ConsoleCommand")]
    pub command: OpsCommand,
    #[serde(default)]
    pub memo: Option<String>,
    #[serde(default)]
    pub confirmation: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct CommandOutcome {
    pub result: CommandResult,
    /// The sanction, daily record, notice, maintenance window, report, room or match the
    /// command acted on.
    pub result_ref: Option<Uuid>,
}
