//! What the console sends to change a player's standing, and what it hears back.
pub use liar_ops_protocol::commands::{
    ActionReason, CommandResult, OpsCommand, ReversalReason, SanctionDuration,
};
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use uuid::Uuid;

/// The TypeScript side of [`OpsCommand`], with the same JSON. The operator service reads the
/// command itself as an `OpsCommand`, which refuses unknown fields; this type only gives the
/// console its shape.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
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
        }
    }
}

/// `command_key` stays the same while the console resends the same command. The memo is for
/// the audit log only; `confirmation` is the retyped target of a measure without an end.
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
    /// The sanction or daily record the command acted on.
    pub result_ref: Option<Uuid>,
}
