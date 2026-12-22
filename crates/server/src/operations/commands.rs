//! Operator commands: who may run each one, what it does to its target, and one answer per key.
//! The rules here know nothing of storage; the store asks them once it has read the target.
use liar_ops_protocol::{
    Role,
    commands::{CommandReceipt, CommandRequest, CommandResult, OpsCommand},
};
use sha2::{Digest, Sha256};
use std::{future::Future, pin::Pin, sync::Arc};
use uuid::Uuid;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SanctionKind {
    NicknameReset,
    PlaySuspension,
    RankingExclusion,
}
impl SanctionKind {
    pub const ALL: [Self; 3] = [
        Self::NicknameReset,
        Self::PlaySuspension,
        Self::RankingExclusion,
    ];
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::NicknameReset => "nickname_reset",
            Self::PlaySuspension => "play_suspension",
            Self::RankingExclusion => "ranking_exclusion",
        }
    }
    pub fn parse(value: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.as_str() == value)
    }
}

/// A sanction as a lift sees it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SanctionState {
    pub kind: SanctionKind,
    pub permanent: bool,
    /// Lifted already, or past its end.
    pub ended: bool,
}

/// Whether a daily completion counts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DailyState {
    Counted,
    Invalidated,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Forbidden;

pub fn lift_result(target: Option<SanctionState>, role: Role) -> Result<CommandResult, Forbidden> {
    let Some(target) = target else {
        return Ok(CommandResult::NotFound);
    };
    if target.kind == SanctionKind::NicknameReset {
        return Ok(CommandResult::Unchanged);
    }
    let needed = if target.permanent {
        Role::Owner
    } else {
        Role::Moderator
    };
    if role < needed {
        return Err(Forbidden);
    }
    Ok(if target.ended {
        CommandResult::Unchanged
    } else {
        CommandResult::Applied
    })
}

pub fn invalidate_result(target: Option<DailyState>) -> CommandResult {
    match target {
        None => CommandResult::NotFound,
        Some(DailyState::Counted) => CommandResult::Applied,
        Some(DailyState::Invalidated) => CommandResult::Unchanged,
    }
}

pub fn restore_result(target: Option<DailyState>) -> CommandResult {
    match target {
        None => CommandResult::NotFound,
        Some(DailyState::Invalidated) => CommandResult::Applied,
        Some(DailyState::Counted) => CommandResult::Unchanged,
    }
}

/// `has_nickname` is None when the account does not exist.
pub fn reset_result(has_nickname: Option<bool>) -> CommandResult {
    match has_nickname {
        None => CommandResult::NotFound,
        Some(true) => CommandResult::Applied,
        Some(false) => CommandResult::Unchanged,
    }
}

/// Measures add up: each one is kept and lifted on its own.
pub fn sanction_result(account_exists: bool) -> CommandResult {
    if account_exists {
        CommandResult::Applied
    } else {
        CommandResult::NotFound
    }
}

/// What a retried key must match: the same operator asking for the same thing.
pub fn command_digest(request: &CommandRequest) -> [u8; 32] {
    let command = serde_json::to_vec(&request.command).expect("Commands always serialize");
    let mut hash = Sha256::new();
    hash.update(b"liar-ops-command-v1\0");
    hash.update(request.actor.operator_id.as_bytes());
    hash.update(command);
    hash.finalize().into()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Accepted {
    pub request: CommandRequest,
    pub digest: [u8; 32],
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stored {
    pub receipt: CommandReceipt,
    /// False when the receipt was already there for this key.
    pub fresh: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StoreRefusal {
    Forbidden,
    KeyReused,
    Unavailable,
}

pub type CommandFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// Applies a command and its receipt together, or returns the receipt the key already has.
pub trait CommandStore: Send + Sync {
    fn apply(&self, accepted: Accepted) -> CommandFuture<'_, Result<Stored, StoreRefusal>>;
    fn receipt(&self, key: Uuid)
    -> CommandFuture<'_, Result<Option<CommandReceipt>, StoreRefusal>>;
}

/// Takes an account out of play that has not started yet, as if it had left on its own.
pub trait PlayWithdrawal: Send + Sync {
    fn withdraw(&self, account: Uuid);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CommandRefusal {
    Malformed,
    Forbidden,
    KeyReused,
    Unavailable,
}
impl From<StoreRefusal> for CommandRefusal {
    fn from(refusal: StoreRefusal) -> Self {
        match refusal {
            StoreRefusal::Forbidden => Self::Forbidden,
            StoreRefusal::KeyReused => Self::KeyReused,
            StoreRefusal::Unavailable => Self::Unavailable,
        }
    }
}

pub struct CommandService {
    store: Arc<dyn CommandStore>,
    withdrawal: Arc<dyn PlayWithdrawal>,
}
impl CommandService {
    pub fn new(store: Arc<dyn CommandStore>, withdrawal: Arc<dyn PlayWithdrawal>) -> Self {
        Self { store, withdrawal }
    }

    pub async fn run(&self, request: CommandRequest) -> Result<CommandReceipt, CommandRefusal> {
        if request.command_key.is_nil()
            || request.actor.operator_id.is_nil()
            || target(&request.command).is_nil()
        {
            return Err(CommandRefusal::Malformed);
        }
        if request.actor.role < request.command.required_role() {
            return Err(CommandRefusal::Forbidden);
        }
        let digest = command_digest(&request);
        let stored = self.store.apply(Accepted { request, digest }).await?;
        if stored.fresh && stored.receipt.result == CommandResult::Applied {
            match request.command {
                OpsCommand::AccountSuspend { account_id, .. }
                | OpsCommand::AccountResetNickname { account_id, .. } => {
                    self.withdrawal.withdraw(account_id);
                }
                _ => {}
            }
        }
        Ok(stored.receipt)
    }

    pub async fn receipt(&self, key: Uuid) -> Result<Option<CommandReceipt>, CommandRefusal> {
        Ok(self.store.receipt(key).await?)
    }
}

fn target(command: &OpsCommand) -> Uuid {
    match *command {
        OpsCommand::AccountResetNickname { account_id, .. }
        | OpsCommand::AccountSuspend { account_id, .. }
        | OpsCommand::AccountExcludeRanking { account_id, .. } => account_id,
        OpsCommand::SanctionLift { sanction_id, .. } => sanction_id,
        OpsCommand::DailyInvalidate { completion_id, .. }
        | OpsCommand::DailyRestore { completion_id, .. } => completion_id,
    }
}
