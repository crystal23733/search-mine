//! Commands operators send to the game server. Only codes travel: no free text, no memo.
//! The role each command needs is decided here, so both processes check the same rule.
use crate::Role;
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

/// Travels between the two servers only; the console sends its own request to the operator
/// service.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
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
        }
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
            } => Role::Owner,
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
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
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
}
impl CommandResult {
    pub const ALL: [Self; 3] = [Self::Applied, Self::Unchanged, Self::NotFound];
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Applied => "applied",
            Self::Unchanged => "unchanged",
            Self::NotFound => "not_found",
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
