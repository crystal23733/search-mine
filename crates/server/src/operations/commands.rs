//! Operator commands: who may run each one, what it does to its target, and one answer per key.
//! The rules here know nothing of storage; the store asks them once it has read the target.
use liar_ops_protocol::{
    Role,
    commands::{
        CommandFamily, CommandReceipt, CommandRequest, CommandResult, OpsCommand, ReportResolution,
    },
    service::ACTIVE_NOTICE_LIMIT,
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

/// A new notice needs a time that is still ahead, room among the notices that have not ended,
/// and an id no notice or window has.
pub fn publish_result(timely: bool, active: i64, taken: bool) -> CommandResult {
    if timely && active < ACTIVE_NOTICE_LIMIT && !taken {
        CommandResult::Applied
    } else {
        CommandResult::Conflict
    }
}

/// A window also needs hours no other open window holds.
pub fn schedule_result(timely: bool, overlaps: bool, active: i64, taken: bool) -> CommandResult {
    if overlaps {
        CommandResult::Conflict
    } else {
        publish_result(timely, active, taken)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoticeState {
    /// Not withdrawn and not ended, whether it has started or not.
    Showing,
    Closed,
    /// Belongs to a window, which is cancelled or ended instead.
    Maintenance,
}

pub fn notice_withdraw_result(target: Option<NoticeState>) -> CommandResult {
    match target {
        None => CommandResult::NotFound,
        Some(NoticeState::Showing) => CommandResult::Applied,
        Some(NoticeState::Closed) => CommandResult::Unchanged,
        Some(NoticeState::Maintenance) => CommandResult::Conflict,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowState {
    Scheduled,
    Paused,
    /// Cancelled or over.
    Closed,
}

/// A window is cancelled before it starts and ended early once it has.
pub fn maintenance_close_result(target: Option<WindowState>, end_now: bool) -> CommandResult {
    match (target, end_now) {
        (None, _) => CommandResult::NotFound,
        (Some(WindowState::Closed), _) => CommandResult::Unchanged,
        (Some(WindowState::Scheduled), false) | (Some(WindowState::Paused), true) => {
            CommandResult::Applied
        }
        (Some(WindowState::Scheduled), true) | (Some(WindowState::Paused), false) => {
            CommandResult::Conflict
        }
    }
}

/// `current` is the switch's value and revision; another change since the read is a conflict.
pub fn switch_result(current: Option<(bool, i64)>, enabled: bool, revision: i64) -> CommandResult {
    match current {
        None => CommandResult::NotFound,
        Some((_, current)) if current != revision => CommandResult::Conflict,
        Some((value, _)) if value == enabled => CommandResult::Unchanged,
        Some(_) => CommandResult::Applied,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReportStatus {
    Open,
    Dismissed,
    Actioned,
}

/// `target` is the report's status and linked measure. `fits` says the measure asked for, if
/// any, exists and is on the reported account. A resolved report keeps its first answer: the
/// same answer again is unchanged, any other conflicts.
pub fn resolve_result(
    target: Option<(ReportStatus, Option<Uuid>)>,
    resolution: &ReportResolution,
    fits: bool,
) -> CommandResult {
    let (status, sanction) = match *resolution {
        ReportResolution::Dismissed { .. } => (ReportStatus::Dismissed, None),
        ReportResolution::Actioned { sanction_id, .. } => (ReportStatus::Actioned, sanction_id),
    };
    match target {
        None => CommandResult::NotFound,
        Some((ReportStatus::Open, _)) if fits => CommandResult::Applied,
        Some((ReportStatus::Open, _)) => CommandResult::Conflict,
        Some(current) if current == (status, sanction) => CommandResult::Unchanged,
        Some(_) => CommandResult::Conflict,
    }
}

/// What a void found, in memory or among the stored results.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VoidTarget {
    /// Running, and ended by this void.
    Voided,
    /// Ended before; `by_operator` when a void ended it.
    Ended {
        by_operator: bool,
    },
    Missing,
}

/// A void never rewrites how a match ended: only the void that ends it applies.
pub fn void_result(target: VoidTarget) -> CommandResult {
    match target {
        VoidTarget::Voided => CommandResult::Applied,
        VoidTarget::Ended { by_operator: true } => CommandResult::Unchanged,
        VoidTarget::Ended { by_operator: false } => CommandResult::Conflict,
        VoidTarget::Missing => CommandResult::NotFound,
    }
}

/// Which commands the listener takes: `LIAR_OPS_COMMANDS` is `disabled`, `operations` or
/// `enabled`. Sanctions wait for the published policy; notices and switches do not.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CommandAccess {
    Disabled,
    Operations,
    All,
}
impl CommandAccess {
    pub const fn allows(self, family: CommandFamily) -> bool {
        match self {
            Self::Disabled => false,
            Self::Operations => matches!(family, CommandFamily::Operations),
            Self::All => true,
        }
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

#[derive(Clone, Debug, PartialEq, Eq)]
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

/// What a command whose effect is held in memory does, run by the store only when its key has
/// no receipt yet.
pub type MemoryEffect =
    Box<dyn FnOnce() -> CommandFuture<'static, Result<CommandResult, StoreRefusal>> + Send>;

/// Applies a command and its receipt together, or returns the receipt the key already has.
pub trait CommandStore: Send + Sync {
    fn apply(&self, accepted: Accepted) -> CommandFuture<'_, Result<Stored, StoreRefusal>>;
    /// For an effect outside the database: looks the key up, runs `effect` only without a
    /// receipt, and records what it did. A failed record leaves the effect in place.
    fn apply_in_memory(
        &self,
        accepted: Accepted,
        effect: MemoryEffect,
    ) -> CommandFuture<'_, Result<Stored, StoreRefusal>>;
    fn receipt(&self, key: Uuid)
    -> CommandFuture<'_, Result<Option<CommandReceipt>, StoreRefusal>>;
}

/// Takes an account out of play that has not started yet, as if it had left on its own.
pub trait PlayWithdrawal: Send + Sync {
    fn withdraw(&self, account: Uuid);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RoomsUnavailable;

/// An operator's measures on the rooms the game server holds in memory.
pub trait RoomOperations: Send + Sync {
    fn close(&self, room: Uuid) -> Result<CommandResult, RoomsUnavailable>;
    fn reset_name(&self, room: Uuid) -> Result<CommandResult, RoomsUnavailable>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MatchesUnavailable;

/// Ends a match or multiplayer round the game server is running.
pub trait MatchOperations: Send + Sync {
    /// `Missing` when no such match is in memory; the store then reads the stored results.
    fn void(&self, id: Uuid) -> CommandFuture<'_, Result<VoidTarget, MatchesUnavailable>>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CommandRefusal {
    /// Not turned on here; answered like a route that does not exist.
    Disabled,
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

/// Reads the service state into memory again after an operations command changes it.
pub trait ServiceRefresh: Send + Sync {
    fn refresh(&self) -> CommandFuture<'_, ()>;
}

pub struct CommandService {
    store: Arc<dyn CommandStore>,
    withdrawal: Arc<dyn PlayWithdrawal>,
    access: CommandAccess,
    refresh: Option<Arc<dyn ServiceRefresh>>,
    rooms: Option<Arc<dyn RoomOperations>>,
    matches: Option<Arc<dyn MatchOperations>>,
}
impl CommandService {
    /// Takes every command; `with_access` narrows it to what the deployment turned on.
    pub fn new(store: Arc<dyn CommandStore>, withdrawal: Arc<dyn PlayWithdrawal>) -> Self {
        Self {
            store,
            withdrawal,
            access: CommandAccess::All,
            refresh: None,
            rooms: None,
            matches: None,
        }
    }

    /// Match voids need the running matches; without them they are unavailable.
    pub fn with_matches(mut self, matches: Arc<dyn MatchOperations>) -> Self {
        self.matches = Some(matches);
        self
    }

    /// Room commands need the rooms; without them they are unavailable.
    pub fn with_rooms(mut self, rooms: Arc<dyn RoomOperations>) -> Self {
        self.rooms = Some(rooms);
        self
    }

    /// The reply to a notice, window or switch command waits until memory holds the change.
    pub fn with_refresh(mut self, refresh: Arc<dyn ServiceRefresh>) -> Self {
        self.refresh = Some(refresh);
        self
    }

    pub fn with_access(mut self, access: CommandAccess) -> Self {
        self.access = access;
        self
    }

    pub async fn run(&self, request: CommandRequest) -> Result<CommandReceipt, CommandRefusal> {
        let CommandRequest {
            command_key,
            actor,
            command,
        } = request;
        if !self.access.allows(command.family()) {
            return Err(CommandRefusal::Disabled);
        }
        if command_key.is_nil() || actor.operator_id.is_nil() {
            return Err(CommandRefusal::Malformed);
        }
        let command = command.checked().ok_or(CommandRefusal::Malformed)?;
        if actor.role < command.required_role() {
            return Err(CommandRefusal::Forbidden);
        }
        let family = command.family();
        let leaving = match command {
            OpsCommand::AccountSuspend { account_id, .. }
            | OpsCommand::AccountResetNickname { account_id, .. } => Some(account_id),
            _ => None,
        };
        let request = CommandRequest {
            command_key,
            actor,
            command,
        };
        let digest = command_digest(&request);
        let accepted = Accepted { request, digest };
        let stored = match accepted.request.command {
            OpsCommand::RoomClose { room_id, .. } | OpsCommand::RoomResetName { room_id, .. } => {
                let rooms = self.rooms.clone().ok_or(CommandRefusal::Unavailable)?;
                let close = matches!(accepted.request.command, OpsCommand::RoomClose { .. });
                let effect: MemoryEffect = Box::new(move || {
                    let done = if close {
                        rooms.close(room_id)
                    } else {
                        rooms.reset_name(room_id)
                    }
                    .map_err(|_| StoreRefusal::Unavailable);
                    Box::pin(async move { done })
                });
                self.store.apply_in_memory(accepted, effect).await?
            }
            OpsCommand::MatchVoid { match_id, .. } => {
                let matches = self.matches.clone().ok_or(CommandRefusal::Unavailable)?;
                let effect: MemoryEffect = Box::new(move || {
                    Box::pin(async move {
                        matches
                            .void(match_id)
                            .await
                            .map(void_result)
                            .map_err(|_| StoreRefusal::Unavailable)
                    })
                });
                self.store.apply_in_memory(accepted, effect).await?
            }
            _ => self.store.apply(accepted).await?,
        };
        if stored.fresh && stored.receipt.result == CommandResult::Applied {
            if let Some(account) = leaving {
                self.withdrawal.withdraw(account);
            }
            if family == CommandFamily::Operations
                && let Some(refresh) = &self.refresh
            {
                refresh.refresh().await;
            }
        }
        Ok(stored.receipt)
    }

    pub async fn receipt(&self, key: Uuid) -> Result<Option<CommandReceipt>, CommandRefusal> {
        Ok(self.store.receipt(key).await?)
    }
}
