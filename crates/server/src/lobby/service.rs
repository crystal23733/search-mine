use super::admission::{AdmissionWork, Job};
use super::*;
use crate::{
    admission::{AdmissionGate, Entry, GateState, Refusal},
    auth::AuthClock,
    online::{
        AdmissionJournal, AuthorityRegistry, BotExecutor, ConnectionAuthority, ConnectionSlots,
        MatchAdmission, MatchRegistry, MatchState,
    },
};
use liar_core::{
    bot::Difficulty,
    game::{PreparedEngine, RuleEngine},
};
use liar_ops_protocol::service::SwitchKey;
use liar_protocol::online::OnlineError;
use std::{
    collections::{HashMap, HashSet, VecDeque},
    sync::{Arc, Mutex},
    time::Duration,
};
use tokio::sync::{Semaphore, oneshot, watch};
use uuid::Uuid;

#[path = "rooms.rs"]
mod rooms;
pub use rooms::LobbyCounts;
#[path = "round_admission.rs"]
mod round_admission;

pub struct PreparedMatch {
    pub(super) engine: PreparedEngine,
    pub(super) seed: [u8; 8],
}
pub trait MatchPreparer: Send + Sync {
    fn prepare(&self, board: PreparedBoard) -> Result<PreparedMatch, OnlineError>;
}
pub struct CoreMatchPreparer;
impl MatchPreparer for CoreMatchPreparer {
    fn prepare(&self, board: PreparedBoard) -> Result<PreparedMatch, OnlineError> {
        let (board, rules, seed) = board.into_parts();
        let engine = RuleEngine::prepare(board, rules).map_err(|_| OnlineError::Unavailable)?;
        Ok(PreparedMatch { engine, seed })
    }
}
pub trait RoomCodeSource: Send + Sync {
    fn code(&self) -> Result<RoomCode, OnlineError>;
}
pub struct OsRoomCodeSource;
impl RoomCodeSource for OsRoomCodeSource {
    fn code(&self) -> Result<RoomCode, OnlineError> {
        let mut bytes = [0; 8];
        getrandom::fill(&mut bytes).map_err(|_| OnlineError::Unavailable)?;
        for byte in &mut bytes {
            *byte = liar_protocol::rooms::ROOM_CODE_ALPHABET[usize::from(*byte & 31)];
        }
        RoomCode::parse(std::str::from_utf8(&bytes).expect("ASCII alphabet"))
            .map_err(|_| OnlineError::Malformed)
    }
}
#[derive(Clone, Copy)]
pub struct LobbyLimits {
    pub capacity: usize,
    pub workers: usize,
}
#[derive(Clone)]
pub struct LobbyAuthentication {
    pub authorities: Arc<AuthorityRegistry>,
    pub clock: Arc<dyn AuthClock>,
}
pub struct LobbyMatchServices {
    pub registry: Arc<MatchRegistry>,
    pub bots: Arc<BotExecutor>,
    pub journal: Arc<dyn AdmissionJournal>,
    /// Maintenance and feature switches, asked under the lobby's own lock.
    pub admission: Arc<dyn AdmissionGate>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LobbyServiceError {
    Policy(LobbyError),
    Online(OnlineError),
    Admission(Refusal),
}
impl From<Refusal> for LobbyServiceError {
    fn from(refusal: Refusal) -> Self {
        Self::Admission(refusal)
    }
}
impl From<LobbyError> for LobbyServiceError {
    fn from(error: LobbyError) -> Self {
        Self::Policy(error)
    }
}
impl From<OnlineError> for LobbyServiceError {
    fn from(error: OnlineError) -> Self {
        Self::Online(error)
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LobbyIdentity {
    Queue(Uuid),
    Room(Uuid),
    Preparing(ReservationKey),
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LobbyView {
    Idle,
    Waiting(LobbyStatus),
    Matched {
        match_id: Uuid,
        own_seat: usize,
        opponent: OpponentKind,
    },
    Failed(OnlineError),
}
impl LobbyView {
    pub fn identity(&self) -> Option<LobbyIdentity> {
        match self {
            Self::Waiting(LobbyStatus::Queued { id, .. }) => Some(LobbyIdentity::Queue(*id)),
            Self::Waiting(LobbyStatus::Room { id, .. }) => Some(LobbyIdentity::Room(*id)),
            Self::Waiting(LobbyStatus::Preparing { key, .. }) => {
                Some(LobbyIdentity::Preparing(*key))
            }
            _ => None,
        }
    }
}
struct Failure {
    error: OnlineError,
    expires: u64,
}
struct ServiceState {
    draining: bool,
    /// Whether the last look at the gate found a window under way.
    paused: bool,
    policy: LobbyState,
    rooms: rooms::RoomState,
    leases: HashMap<Uuid, ConnectionAuthority>,
    jobs: HashMap<ReservationKey, Job>,
    failures: HashMap<Uuid, Failure>,
    failure_order: VecDeque<Uuid>,
}
pub struct LobbyService {
    inner: Mutex<ServiceState>,
    limits: LobbyLimits,
    capacity: Arc<Semaphore>,
    boards: Arc<dyn BoardSource>,
    preparer: Arc<dyn MatchPreparer>,
    codes: Arc<dyn RoomCodeSource>,
    registry: Arc<MatchRegistry>,
    bots: Arc<BotExecutor>,
    journal: Arc<dyn AdmissionJournal>,
    pub(super) admission: Arc<dyn AdmissionGate>,
    authentication: LobbyAuthentication,
    round_connections: Option<ConnectionSlots>,
}
impl LobbyService {
    pub(crate) fn authentication(&self) -> &LobbyAuthentication {
        &self.authentication
    }
    pub(crate) fn now_ms(&self) -> u64 {
        self.registry.now_ms()
    }
    pub fn new(
        limits: LobbyLimits,
        boards: Arc<dyn BoardSource>,
        preparer: Arc<dyn MatchPreparer>,
        codes: Arc<dyn RoomCodeSource>,
        matches: LobbyMatchServices,
        authentication: LobbyAuthentication,
    ) -> Result<Arc<Self>, LobbyServiceError> {
        Self::new_inner(
            limits,
            boards,
            preparer,
            codes,
            matches,
            authentication,
            None,
        )
    }

    pub fn new_with_round_connections(
        limits: LobbyLimits,
        boards: Arc<dyn BoardSource>,
        preparer: Arc<dyn MatchPreparer>,
        codes: Arc<dyn RoomCodeSource>,
        matches: LobbyMatchServices,
        authentication: LobbyAuthentication,
        sockets: ConnectionSlots,
    ) -> Result<Arc<Self>, LobbyServiceError> {
        Self::new_inner(
            limits,
            boards,
            preparer,
            codes,
            matches,
            authentication,
            Some(sockets),
        )
    }

    fn new_inner(
        limits: LobbyLimits,
        boards: Arc<dyn BoardSource>,
        preparer: Arc<dyn MatchPreparer>,
        codes: Arc<dyn RoomCodeSource>,
        matches: LobbyMatchServices,
        authentication: LobbyAuthentication,
        round_connections: Option<ConnectionSlots>,
    ) -> Result<Arc<Self>, LobbyServiceError> {
        let LobbyMatchServices {
            registry,
            bots,
            journal,
            admission,
        } = matches;
        if !(1..=4096).contains(&limits.capacity)
            || !(1..=64).contains(&limits.workers)
            || limits.workers > limits.capacity
        {
            return Err(OnlineError::Capacity.into());
        }
        if registry.uses_authorities(&authentication.authorities) {
            return Err(OnlineError::Malformed.into());
        }
        let runtime =
            tokio::runtime::Handle::try_current().map_err(|_| OnlineError::Unavailable)?;
        let service = Arc::new(Self {
            inner: Mutex::new(ServiceState {
                draining: false,
                paused: false,
                policy: LobbyState::new(limits.capacity)?,
                rooms: rooms::RoomState::new(limits.capacity)?,
                leases: HashMap::new(),
                jobs: HashMap::new(),
                failures: HashMap::new(),
                failure_order: VecDeque::new(),
            }),
            limits,
            capacity: Arc::new(Semaphore::new(limits.workers)),
            boards,
            preparer,
            codes,
            registry,
            bots,
            journal,
            admission,
            authentication,
            round_connections,
        });
        let weak = Arc::downgrade(&service);
        runtime.spawn(async move {
            let mut interval = tokio::time::interval(Duration::from_millis(20));
            interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
            loop {
                interval.tick().await;
                let Some(service) = weak.upgrade() else {
                    break;
                };
                let _ = service.tick();
            }
        });
        Ok(service)
    }
    pub fn begin_drain(&self) -> Result<(), LobbyServiceError> {
        let mut inner = self.inner.lock().map_err(|_| OnlineError::Unavailable)?;
        self.registry.begin_drain()?;
        if !inner.draining {
            inner.draining = true;
            inner.policy = LobbyState::new(self.limits.capacity)?;
            inner.rooms = rooms::RoomState::new(self.limits.capacity)?;
            inner.jobs.clear();
            inner.leases.clear();
            inner.failures.clear();
            inner.failure_order.clear();
        }
        Ok(())
    }
    pub fn admissions_drained(&self) -> bool {
        self.inner.lock().is_ok_and(|inner| inner.draining)
            && self.capacity.available_permits() == self.limits.workers
    }
    pub fn status(&self, authority: &ConnectionAuthority) -> Result<LobbyView, LobbyServiceError> {
        let account = authority.account();
        if account.is_nil() {
            return Err(OnlineError::Malformed.into());
        }
        let mut inner = self.inner.lock().map_err(|_| OnlineError::Unavailable)?;
        self.authentication.authorities.with_authority(
            authority,
            self.authentication.clock.now(),
            || (),
        )?;
        if !inner.draining {
            self.advance(&mut inner, self.registry.now_ms())?;
            self.dispatch(&mut inner);
        }
        self.authentication.authorities.with_authority(
            authority,
            self.authentication.clock.now(),
            || self.view(&inner, account),
        )?
    }
    pub fn join(
        &self,
        authority: &ConnectionAuthority,
        difficulty: Difficulty,
    ) -> Result<LobbyView, LobbyServiceError> {
        let account = authority.account();
        self.change(authority, Some(Entry::QuickMatch), true, |policy, now| {
            let id = match policy.status(account) {
                Some(LobbyStatus::Queued { id, .. }) => id,
                _ => Uuid::new_v4(),
            };
            policy.join(account, id, difficulty, now)?;
            Ok(())
        })
    }
    pub fn create_room(
        &self,
        authority: &ConnectionAuthority,
    ) -> Result<LobbyView, LobbyServiceError> {
        let account = authority.account();
        self.change(authority, Some(Entry::FriendRoom), true, |policy, now| {
            if matches!(
                policy.status(account),
                Some(LobbyStatus::Room { own_seat: 0, .. })
            ) {
                return Ok(());
            }
            let id = Uuid::new_v4();
            for _ in 0..8 {
                match policy.create_room(account, id, self.codes.code()?, now) {
                    Ok(_) => return Ok(()),
                    Err(LobbyError::Collision) => {}
                    Err(error) => return Err(error.into()),
                }
            }
            Err(LobbyError::Collision.into())
        })
    }
    pub fn join_room(
        &self,
        authority: &ConnectionAuthority,
        code: RoomCode,
    ) -> Result<LobbyView, LobbyServiceError> {
        let account = authority.account();
        self.change(authority, Some(Entry::FriendRoom), true, |policy, now| {
            policy.join_room(account, code, now)?;
            Ok(())
        })
    }
    pub fn ready(
        &self,
        authority: &ConnectionAuthority,
        room: Uuid,
        ready: bool,
    ) -> Result<LobbyView, LobbyServiceError> {
        let account = authority.account();
        let entry = ready.then_some(Entry::FriendReady);
        self.change(authority, entry, false, |policy, now| {
            policy.ready(account, room, ready, now)?;
            Ok(())
        })
    }
    pub fn cancel(
        &self,
        authority: &ConnectionAuthority,
        identity: LobbyIdentity,
    ) -> Result<LobbyView, LobbyServiceError> {
        let account = authority.account();
        self.change(authority, None, false, |policy, now| {
            if let Some(status) = policy.status(account) {
                let current = LobbyView::Waiting(status).identity();
                if current != Some(identity) {
                    return Err(LobbyError::Stale.into());
                }
            }
            policy.cancel(account, now)?;
            Ok(())
        })
    }
    /// Takes an account out of the queue, its code room and any room whose round has not
    /// started, as if it had left on its own. Running matches and rounds are not touched.
    pub fn withdraw_before_play(&self, account: Uuid) {
        let Ok(mut inner) = self.inner.lock() else {
            return;
        };
        let now = self.registry.now_ms();
        if self.advance(&mut inner, now).is_err() {
            return;
        }
        // Nothing to undo when the account was not waiting anywhere.
        let _ = inner.policy.cancel(account, now);
        inner.rooms.withdraw(account, now);
        Self::release_inactive(&mut inner);
        self.dispatch(&mut inner);
    }
    /// An operator's measure on a room, under the lobby's lock and clock. None when the lobby
    /// cannot take it now; otherwise None inside when there is no such room.
    pub(crate) fn operate_room(
        &self,
        measure: impl FnOnce(&mut crate::rooms::RoomPolicy, u64) -> Option<bool>,
    ) -> Option<Option<bool>> {
        let mut inner = self.inner.lock().ok()?;
        if inner.draining {
            return None;
        }
        let now = self.registry.now_ms();
        self.advance(&mut inner, now).ok()?;
        let outcome = inner.rooms.operate(|policy| measure(policy, now));
        Self::release_inactive(&mut inner);
        Some(outcome)
    }
    fn change(
        &self,
        authority: &ConnectionAuthority,
        entry: Option<Entry>,
        may_join: bool,
        apply: impl FnOnce(&mut LobbyState, u64) -> Result<(), LobbyServiceError>,
    ) -> Result<LobbyView, LobbyServiceError> {
        let account = authority.account();
        if account.is_nil() {
            return Err(OnlineError::Malformed.into());
        }
        let mut inner = self.inner.lock().map_err(|_| OnlineError::Unavailable)?;
        if inner.draining {
            return Err(OnlineError::Unavailable.into());
        }
        let now = self.registry.now_ms();
        self.authentication.authorities.with_authority(
            authority,
            self.authentication.clock.now(),
            || (),
        )?;
        self.advance(&mut inner, now)?;
        if let Some(entry) = entry {
            self.admission.admit(entry)?;
        }
        let result = self.authentication.authorities.with_authority(
            authority,
            self.authentication.clock.now(),
            || {
                if inner.rooms.contains(account) {
                    return Err(LobbyError::Busy.into());
                }
                if may_join
                    && inner.policy.status(account).is_none()
                    && inner.policy.used() + inner.rooms.members() >= self.limits.capacity
                {
                    return Err(LobbyError::Capacity.into());
                }
                if self.registry.is_occupied(account)? {
                    return Err(LobbyError::Busy.into());
                }
                apply(&mut inner.policy, now)?;
                if inner.policy.status(account).is_some() {
                    inner.leases.insert(account, authority.clone());
                }
                inner.failures.remove(&account);
                inner.failure_order.retain(|id| *id != account);
                self.view(&inner, account)
            },
        )?;
        Self::release_inactive(&mut inner);
        self.dispatch(&mut inner);
        result
    }
    fn view(&self, inner: &ServiceState, account: Uuid) -> Result<LobbyView, LobbyServiceError> {
        match self.registry.for_account(account) {
            Ok(handle) => {
                let seat = handle.seat(account)?;
                Ok(LobbyView::Matched {
                    match_id: handle.id(),
                    own_seat: seat.index(),
                    opponent: if handle.is_bot(seat.other()) {
                        OpponentKind::Bot
                    } else {
                        OpponentKind::Human
                    },
                })
            }
            Err(OnlineError::NotMatched) => {
                Ok(if let Some(status) = inner.policy.status(account) {
                    LobbyView::Waiting(status)
                } else if let Some(failure) = inner.failures.get(&account) {
                    LobbyView::Failed(failure.error)
                } else {
                    LobbyView::Idle
                })
            }
            Err(error) => Err(error.into()),
        }
    }
    fn tick(&self) -> Result<(), LobbyServiceError> {
        let mut inner = self.inner.lock().map_err(|_| OnlineError::Unavailable)?;
        if inner.draining {
            return Ok(());
        }
        self.advance(&mut inner, self.registry.now_ms())?;
        self.dispatch(&mut inner);
        Ok(())
    }
    fn advance(&self, inner: &mut ServiceState, now: u64) -> Result<(), LobbyServiceError> {
        // A window that has just started clears waiting play; what is already starting goes on.
        let paused = self.admission.state() == GateState::Paused;
        if paused && !inner.paused {
            inner.policy.close_waiting();
            inner.rooms.close_waiting();
            Self::release_inactive(inner);
        }
        inner.paused = paused;
        inner
            .policy
            .set_backfill(self.admission.enabled(SwitchKey::BotBackfill));
        self.discard_revoked(inner, now)?;
        inner.policy.tick(now)?;
        inner.rooms.advance(&self.authentication, now)?;
        inner.failures.retain(|_, failure| now < failure.expires);
        inner
            .failure_order
            .retain(|id| inner.failures.contains_key(id));
        let live: HashSet<_> = inner
            .policy
            .reservations()
            .iter()
            .map(|res| res.key)
            .collect();
        inner.jobs.retain(|key, _| live.contains(key));
        let mut completed = Vec::new();
        for (key, job) in &mut inner.jobs {
            match job.result.try_recv() {
                Ok(result) => completed.push((*key, result)),
                Err(oneshot::error::TryRecvError::Empty) => {}
                Err(oneshot::error::TryRecvError::Closed) => {
                    completed.push((*key, Err(OnlineError::Unavailable)))
                }
            }
        }
        for (key, result) in completed {
            inner.jobs.remove(&key);
            let Some(reservation) = inner
                .policy
                .reservations()
                .into_iter()
                .find(|res| res.key == key)
            else {
                if let Ok(ready) = result {
                    ready.receipt.discard_later();
                }
                continue;
            };
            let leases = reservation
                .players
                .map(|account| account.and_then(|account| inner.leases.get(&account).cloned()));
            if leases.iter().flatten().count() != reservation.players.iter().flatten().count() {
                return Err(OnlineError::Unauthorized.into());
            }
            let result = match result {
                Ok(ready) => {
                    let original_tokens = ready
                        .participants
                        .each_ref()
                        .map(|lease| lease.as_ref().map(ConnectionAuthority::token));
                    let current_tokens = leases
                        .each_ref()
                        .map(|lease| lease.as_ref().map(ConnectionAuthority::token));
                    if ready.reservation != reservation || original_tokens != current_tokens {
                        ready.receipt.discard_later();
                        continue;
                    }
                    Ok(ready)
                }
                Err(error) => Err(error),
            };
            let mut receipt = None;
            let state = result.and_then(|ready| {
                receipt = Some(ready.receipt);
                let engine = ready
                    .prepared
                    .engine
                    .start(now)
                    .map_err(|_| OnlineError::Unavailable)?;
                MatchState::new(
                    ready.id,
                    engine,
                    reservation.players,
                    ready.prepared.seed,
                    now,
                )
            });
            let started = match state {
                Ok(state) => {
                    // Admission owns the atomic guard; do not recursively lock its registry.
                    let admitted = self.registry.create_admitted(
                        state,
                        MatchAdmission {
                            authorities: self.authentication.authorities.clone(),
                            clock: self.authentication.clock.clone(),
                            participants: leases.clone(),
                        },
                        (reservation.opponent == OpponentKind::Bot)
                            .then(|| (reservation.difficulty, self.bots.clone())),
                    );
                    match admitted {
                        Err(OnlineError::Unauthorized) => Err(OnlineError::Unauthorized),
                        result => Ok(result),
                    }
                }
                Err(error) => {
                    let participants: Vec<_> = leases.iter().flatten().collect();
                    self.authentication.authorities.with_authorities(
                        &participants,
                        self.authentication.clock.now(),
                        || Err(error),
                    )
                }
            };
            let started = match started {
                Ok(started) => started,
                Err(OnlineError::Unauthorized) => {
                    if let Some(receipt) = receipt {
                        receipt.discard_later();
                    }
                    continue;
                }
                Err(error) => Err(error),
            };
            // The reservation remains live under this lock at the same captured timestamp.
            inner.policy.commit(key, now)?;
            if let Some(receipt) = receipt {
                if started.is_ok() {
                    receipt.commit();
                } else {
                    receipt.discard_later();
                }
            }
            if let Err(error) = started {
                for account in reservation.players.into_iter().flatten() {
                    self.record_failure(inner, account, error, now);
                }
            }
        }
        self.discard_revoked(inner, now)?;
        Self::release_inactive(inner);
        Ok(())
    }
    fn discard_revoked(&self, inner: &mut ServiceState, now: u64) -> Result<(), LobbyServiceError> {
        let auth_now = self.authentication.clock.now();
        let mut revoked = Vec::new();
        for (account, lease) in &inner.leases {
            match self
                .authentication
                .authorities
                .with_authority(lease, auth_now, || ())
            {
                Ok(()) => {}
                Err(OnlineError::Unauthorized) => revoked.push(*account),
                Err(error) => return Err(error.into()),
            }
        }
        for account in revoked {
            inner.policy.cancel(account, now)?;
            inner.leases.remove(&account);
        }
        Ok(())
    }
    fn release_inactive(inner: &mut ServiceState) {
        inner
            .leases
            .retain(|account, _| inner.policy.status(*account).is_some());
    }
    fn record_failure(
        &self,
        inner: &mut ServiceState,
        account: Uuid,
        error: OnlineError,
        now: u64,
    ) {
        inner.failure_order.retain(|id| *id != account);
        if inner.failures.len() >= self.limits.capacity
            && !inner.failures.contains_key(&account)
            && let Some(oldest) = inner.failure_order.pop_front()
        {
            inner.failures.remove(&oldest);
        }
        inner.failure_order.push_back(account);
        inner.failures.insert(
            account,
            Failure {
                error,
                expires: now.saturating_add(30000),
            },
        );
    }
    fn dispatch(&self, inner: &mut ServiceState) {
        let mut reservations = inner.policy.reservations();
        reservations.sort_by_key(|res| res.key.generation);
        let live: HashSet<_> = reservations.iter().map(|res| res.key).collect();
        inner.jobs.retain(|key, _| live.contains(key));
        for reservation in reservations {
            if inner.jobs.contains_key(&reservation.key) {
                continue;
            }
            let Ok(permit) = self.capacity.clone().try_acquire_owned() else {
                break;
            };
            let participants = reservation
                .players
                .map(|account| account.and_then(|account| inner.leases.get(&account).cloned()));
            if participants.iter().flatten().count() != reservation.players.iter().flatten().count()
            {
                continue;
            }
            let (cancel, canceled) = watch::channel(false);
            let (completed, result) = oneshot::channel();
            inner.jobs.insert(reservation.key, Job { result, cancel });
            let work = AdmissionWork {
                boards: self.boards.clone(),
                preparer: self.preparer.clone(),
                journal: self.journal.clone(),
                permit,
                reservation,
                participants,
            };
            tokio::spawn(work.run(canceled, completed));
        }
    }
}
