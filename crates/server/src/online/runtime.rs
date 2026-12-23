use super::*;
use crate::auth::AuthClock;
use liar_core::game::{
    AnalysisResult, Rejection, Seat,
    multiplayer::{MAX_RACE_PLAYERS, MIN_RACE_PLAYERS},
};
use liar_ops_protocol::live::{LIVE_PAGE_SIZE, LiveMatch, LiveMatchKind, LiveMatches, LiveSeat};
use liar_protocol::online::{OnlineError, OnlineEvent, OnlineInput};
use std::{
    collections::{HashMap, HashSet},
    sync::{Arc, Mutex, PoisonError, Weak},
    time::Duration,
};
use tokio::sync::{OwnedSemaphorePermit, Semaphore, mpsc, oneshot};
use uuid::Uuid;

struct RegistryState {
    draining: bool,
    unresolved: HashSet<Uuid>,
    failed: bool,
    matches: HashMap<Uuid, MatchHandle>,
    race_reservations: HashSet<Uuid>,
    rounds: HashMap<Uuid, RoundHandle>,
    accounts: HashMap<Uuid, Uuid>,
}
pub struct MatchRegistry {
    inner: Mutex<RegistryState>,
    pub(super) limits: MatchLimits,
    pub(super) clock: Arc<dyn MatchClock>,
    pub(super) auth_clock: Arc<dyn AuthClock>,
    pub(super) authorities: Arc<AuthorityRegistry>,
    pub(super) results: Arc<dyn ResultRepository>,
    capacity: Arc<Semaphore>,
    pub(super) proofs: Arc<Semaphore>,
}

pub struct RaceReservation {
    id: Uuid,
    count: usize,
    registry: Arc<MatchRegistry>,
    _match_slot: OwnedSemaphorePermit,
    socket_slots: Arc<OwnedSemaphorePermit>,
}

impl Drop for RaceReservation {
    fn drop(&mut self) {
        if let Ok(mut inner) = self.registry.inner.lock() {
            inner.race_reservations.remove(&self.id);
            inner.rounds.remove(&self.id);
            inner.accounts.retain(|_, id| *id != self.id);
            inner.failed |= inner.unresolved.remove(&self.id);
        }
    }
}

pub(super) struct HandleInner {
    pub id: Uuid,
    players: [Option<Uuid>; 2],
    tx: mpsc::Sender<Ingress>,
    ingress: Mutex<u64>,
    clock: Arc<dyn MatchClock>,
    outgoing: usize,
    started_ms: u64,
    safe_cells: u16,
    /// Written by the actor when it changes, read by operators without its mailbox.
    seats: Mutex<[LiveSeat; 2]>,
}
#[derive(Clone)]
pub struct MatchHandle(pub(super) Arc<HandleInner>);
pub struct MatchConnection {
    handle: MatchHandle,
    authority: ConnectionAuthority,
    seat: Seat,
    epoch: u32,
    receiver: mpsc::Receiver<OnlineEvent>,
}
#[derive(Clone)]
pub struct MatchAdmission {
    pub authorities: Arc<AuthorityRegistry>,
    pub clock: Arc<dyn AuthClock>,
    pub participants: [Option<ConnectionAuthority>; 2],
}
pub(super) struct Ingress {
    pub at: u64,
    pub event: Event,
}
pub(super) enum Event {
    Attach {
        authority: ConnectionAuthority,
        seat: Seat,
        outgoing: mpsc::Sender<OnlineEvent>,
        reply: oneshot::Sender<Result<u32, OnlineError>>,
    },
    Input {
        authority: ConnectionAuthority,
        seat: Seat,
        input: OnlineInput,
    },
    Reject {
        authority: ConnectionAuthority,
        seat: Seat,
        code: OnlineError,
    },
    Disconnect {
        account: Uuid,
        token: Uuid,
        seat: Seat,
        epoch: u32,
    },
    Tick,
    Proof {
        seat: Seat,
        token: Uuid,
        result: Result<AnalysisResult, Rejection>,
    },
    /// An operator's void, answered from inside the actor.
    Void {
        reply: oneshot::Sender<Result<VoidOutcome, OnlineError>>,
    },
}

/// What an operator's void did to a match the server held.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VoidOutcome {
    /// It was running, and the void ended it.
    Voided,
    /// It had ended already and keeps that end; `by_operator` when a void ended it.
    AlreadyEnded { by_operator: bool },
}
impl MatchRegistry {
    pub(crate) fn uses_authorities(&self, authorities: &Arc<AuthorityRegistry>) -> bool {
        Arc::ptr_eq(&self.authorities, authorities)
    }
    pub fn now_ms(&self) -> u64 {
        self.clock.now_ms()
    }
    pub fn new(
        limits: MatchLimits,
        clock: Arc<dyn MatchClock>,
        auth_clock: Arc<dyn AuthClock>,
        authorities: Arc<AuthorityRegistry>,
        results: Arc<dyn ResultRepository>,
    ) -> Result<Arc<Self>, OnlineError> {
        if limits.matches == 0
            || limits.matches > 10000
            || !(4..=1024).contains(&limits.mailbox)
            || !(4..=256).contains(&limits.outgoing)
            || !(1..=64).contains(&limits.proof_workers)
        {
            return Err(OnlineError::Capacity);
        }
        Ok(Arc::new(Self {
            inner: Mutex::new(RegistryState {
                draining: false,
                unresolved: HashSet::new(),
                failed: false,
                matches: HashMap::new(),
                race_reservations: HashSet::new(),
                rounds: HashMap::new(),
                accounts: HashMap::new(),
            }),
            limits,
            clock,
            auth_clock,
            authorities,
            results,
            capacity: Arc::new(Semaphore::new(limits.matches)),
            proofs: Arc::new(Semaphore::new(limits.proof_workers)),
        }))
    }
    pub fn create(self: &Arc<Self>, state: MatchState) -> Result<MatchHandle, OnlineError> {
        self.create_inner(state, None, None)
    }
    pub fn reserve_race(
        self: &Arc<Self>,
        id: Uuid,
        accounts: &[Uuid],
        connections: &ConnectionSlots,
    ) -> Result<RaceReservation, OnlineError> {
        if id.is_nil()
            || !(MIN_RACE_PLAYERS..=MAX_RACE_PLAYERS).contains(&accounts.len())
            || accounts
                .iter()
                .enumerate()
                .any(|(index, account)| account.is_nil() || accounts[..index].contains(account))
        {
            return Err(OnlineError::Malformed);
        }
        let mut inner = self.inner.lock().map_err(|_| OnlineError::Unavailable)?;
        if inner.draining {
            return Err(OnlineError::Unavailable);
        }
        if inner.race_reservations.contains(&id)
            || inner.matches.contains_key(&id)
            || accounts
                .iter()
                .any(|account| inner.accounts.contains_key(account))
        {
            return Err(OnlineError::NotMatched);
        }
        let match_slot = self
            .capacity
            .clone()
            .try_acquire_owned()
            .map_err(|_| OnlineError::Capacity)?;
        let socket_slots = connections.reserve(accounts.len() as u32)?;
        inner.race_reservations.insert(id);
        for account in accounts {
            inner.accounts.insert(*account, id);
        }
        Ok(RaceReservation {
            id,
            count: accounts.len(),
            registry: self.clone(),
            _match_slot: match_slot,
            socket_slots: Arc::new(socket_slots),
        })
    }

    pub fn is_occupied(&self, account: Uuid) -> Result<bool, OnlineError> {
        Ok(self
            .inner
            .lock()
            .map_err(|_| OnlineError::Unavailable)?
            .accounts
            .contains_key(&account))
    }

    pub fn admit_round(
        self: &Arc<Self>,
        reservation: RaceReservation,
        state: RoundState,
        admission: RoundAdmission,
    ) -> Result<RoundHandle, OnlineError> {
        let runtime =
            tokio::runtime::Handle::try_current().map_err(|_| OnlineError::Unavailable)?;
        let id = state.key().round_id;
        if id != reservation.id
            || reservation.count != state.accounts().len()
            || !Arc::ptr_eq(self, &reservation.registry)
            || self.uses_authorities(&admission.authentication.authorities)
            || !admission
                .leases
                .iter()
                .map(ConnectionAuthority::account)
                .eq(state.accounts().iter().copied())
        {
            return Err(OnlineError::Malformed);
        }
        let authentication = admission.authentication.clone();
        let leases: Vec<_> = admission.leases.clone();
        let references: Vec<_> = leases.iter().collect();
        authentication.authorities.with_authorities(
            &references,
            authentication.clock.now(),
            || {
                let mut inner = self.inner.lock().map_err(|_| OnlineError::Unavailable)?;
                if inner.draining
                    || !inner.race_reservations.contains(&id)
                    || inner.rounds.contains_key(&id)
                    || !state
                        .accounts()
                        .iter()
                        .all(|account| inner.accounts.get(account) == Some(&id))
                {
                    return Err(OnlineError::Unavailable);
                }
                let round = super::round_actor::spawn(
                    &runtime,
                    state,
                    admission,
                    self,
                    reservation.socket_slots.clone(),
                    reservation,
                );
                inner.unresolved.insert(id);
                inner.rounds.insert(id, round.clone());
                Ok(round)
            },
        )?
    }

    pub fn round_for_account(&self, account: Uuid) -> Result<RoundHandle, OnlineError> {
        let inner = self.inner.lock().map_err(|_| OnlineError::Unavailable)?;
        inner
            .accounts
            .get(&account)
            .and_then(|id| inner.rounds.get(id))
            .cloned()
            .ok_or(OnlineError::NotMatched)
    }

    pub(super) fn release_round_account(&self, id: Uuid, account: Uuid) {
        if let Ok(mut inner) = self.inner.lock()
            && inner.accounts.get(&account) == Some(&id)
        {
            inner.accounts.remove(&account);
        }
    }
    pub fn create_admitted(
        self: &Arc<Self>,
        state: MatchState,
        admission: MatchAdmission,
        bot: Option<(liar_core::bot::Difficulty, Arc<BotExecutor>)>,
    ) -> Result<MatchHandle, OnlineError> {
        let players = state.players();
        if self.uses_authorities(&admission.authorities)
            || state.view(Seat::One).phase != liar_protocol::game::GamePhase::Countdown
            || admission
                .participants
                .each_ref()
                .map(|lease| lease.as_ref().map(ConnectionAuthority::account))
                != players
        {
            return Err(OnlineError::Malformed);
        }
        let driver = if let Some((difficulty, executor)) = bot {
            let seat = match players {
                [Some(_), None] => Seat::Two,
                [None, Some(_)] => Seat::One,
                _ => return Err(OnlineError::Malformed),
            };
            Some(super::bot::BotDriver::new(seat, difficulty, executor))
        } else {
            if players.iter().any(Option::is_none) {
                return Err(OnlineError::Malformed);
            }
            None
        };
        let leases: Vec<_> = admission.participants.iter().flatten().collect();
        admission
            .authorities
            .with_authorities(&leases, admission.clock.now(), || {
                self.create_inner(state, driver, Some(admission.clone()))
            })?
    }
    fn create_inner(
        self: &Arc<Self>,
        state: MatchState,
        bot: Option<super::bot::BotDriver>,
        admission: Option<MatchAdmission>,
    ) -> Result<MatchHandle, OnlineError> {
        let mut inner = self.inner.lock().map_err(|_| OnlineError::Unavailable)?;
        if inner.draining {
            return Err(OnlineError::Unavailable);
        }
        let id = state.id();
        let players = state.players();
        if inner.matches.contains_key(&id)
            || inner.race_reservations.contains(&id)
            || players
                .iter()
                .flatten()
                .any(|account| inner.accounts.contains_key(account))
        {
            return Err(OnlineError::NotMatched);
        }
        let permit = self
            .capacity
            .clone()
            .try_acquire_owned()
            .map_err(|_| OnlineError::Capacity)?;
        let (tx, receiver) = mpsc::channel(self.limits.mailbox);
        let handle = MatchHandle(Arc::new(HandleInner {
            id,
            players,
            tx,
            ingress: Mutex::new(0),
            clock: self.clock.clone(),
            outgoing: self.limits.outgoing,
            started_ms: self.clock.now_ms(),
            safe_cells: state.safe_cells(),
            seats: Mutex::new(state.live_seats()),
        }));
        inner.unresolved.insert(id);
        inner.matches.insert(id, handle.clone());
        for account in players.iter().flatten() {
            inner.accounts.insert(*account, id);
        }
        super::actor::spawn(
            state,
            receiver,
            Arc::downgrade(&handle.0),
            self,
            permit,
            bot,
            admission,
        );
        Ok(handle)
    }
    pub fn create_with_bot(
        self: &Arc<Self>,
        state: MatchState,
        difficulty: liar_core::bot::Difficulty,
        executor: Arc<BotExecutor>,
    ) -> Result<MatchHandle, OnlineError> {
        let seat = match state.players() {
            [Some(_), None] => Seat::Two,
            [None, Some(_)] => Seat::One,
            _ => return Err(OnlineError::Malformed),
        };
        self.create_inner(
            state,
            Some(super::bot::BotDriver::new(seat, difficulty, executor)),
            None,
        )
    }
    pub fn for_account(&self, account: Uuid) -> Result<MatchHandle, OnlineError> {
        let inner = self.inner.lock().map_err(|_| OnlineError::Unavailable)?;
        inner
            .accounts
            .get(&account)
            .and_then(|id| inner.matches.get(id))
            .cloned()
            .ok_or(OnlineError::NotMatched)
    }
    pub fn by_id(&self, id: Uuid) -> Result<MatchHandle, OnlineError> {
        self.inner
            .lock()
            .map_err(|_| OnlineError::Unavailable)?
            .matches
            .get(&id)
            .cloned()
            .ok_or(OnlineError::NotMatched)
    }
    /// Voids a match or multiplayer round held here; None when there is none by that id.
    pub async fn void(&self, id: Uuid) -> Result<Option<VoidOutcome>, OnlineError> {
        let running = {
            let inner = self.inner.lock().map_err(|_| OnlineError::Unavailable)?;
            match (inner.matches.get(&id), inner.rounds.get(&id)) {
                (Some(handle), _) => Running::Duel(handle.0.clone()),
                (None, Some(round)) => Running::Race(round.clone()),
                (None, None) => return Ok(None),
            }
        };
        let (reply, answer) = oneshot::channel();
        match running {
            Running::Duel(handle) => handle.enqueue(Event::Void { reply })?,
            Running::Race(round) => round.void(reply)?,
        }
        answer
            .await
            .map_err(|_| OnlineError::Unavailable)?
            .map(Some)
    }
    pub fn begin_drain(&self) -> Result<(), OnlineError> {
        let mut inner = self.inner.lock().map_err(|_| OnlineError::Unavailable)?;
        inner.draining = true;
        Ok(())
    }
    pub fn accepting(&self) -> bool {
        self.inner.lock().is_ok_and(|inner| !inner.draining)
    }
    pub fn drained(&self) -> Result<bool, OnlineError> {
        let inner = self.inner.lock().map_err(|_| OnlineError::Unavailable)?;
        if !inner.draining || inner.failed {
            return Err(OnlineError::Unavailable);
        }
        Ok(inner.unresolved.is_empty() && inner.race_reservations.is_empty())
    }
    pub(super) fn recorded(&self, id: Uuid, saved: bool) {
        if let Ok(mut inner) = self.inner.lock() {
            inner.unresolved.remove(&id);
            inner.failed |= !saved;
        }
    }
    pub(super) fn finish(&self, id: Uuid, remove: bool) {
        if let Ok(mut inner) = self.inner.lock() {
            inner.accounts.retain(|_, current| *current != id);
            if remove {
                inner.failed |= inner.unresolved.remove(&id);
                inner.matches.remove(&id);
            }
        }
    }
}
/// Matches held by the registry, by kind, for operators.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MatchCounts {
    pub duel: u32,
    pub bot: u32,
    pub race: u32,
    /// Multiplayer rounds whose seats are claimed but whose actor has not started.
    pub preparing: u32,
}
impl MatchRegistry {
    /// Counts under the registry lock; no match actor is asked anything.
    pub fn live_counts(&self) -> Result<MatchCounts, OnlineError> {
        let inner = self.inner.lock().map_err(|_| OnlineError::Unavailable)?;
        let bot = inner
            .matches
            .values()
            .filter(|handle| handle.0.players.iter().any(Option::is_none))
            .count();
        let preparing = inner
            .race_reservations
            .iter()
            .filter(|id| !inner.rounds.contains_key(id))
            .count();
        Ok(MatchCounts {
            duel: count(inner.matches.len() - bot),
            bot: count(bot),
            race: count(inner.rounds.len()),
            preparing: count(preparing),
        })
    }
    /// One page in match ID order. Only references are copied under the registry lock; each
    /// match's own summary is read after it is released, never through the actor's mailbox.
    pub fn live_matches(&self, after: Option<Uuid>) -> Result<LiveMatches, OnlineError> {
        let now = self.clock.now_ms();
        let mut found: Vec<(Uuid, Running)> = {
            let inner = self.inner.lock().map_err(|_| OnlineError::Unavailable)?;
            let duels = inner
                .matches
                .iter()
                .map(|(id, handle)| (*id, Running::Duel(handle.0.clone())));
            let races = inner
                .rounds
                .iter()
                .map(|(id, round)| (*id, Running::Race(round.clone())));
            duels
                .chain(races)
                .filter(|(id, _)| after.is_none_or(|after| *id > after))
                .collect()
        };
        found.sort_unstable_by_key(|(id, _)| *id);
        let more = found.len() > LIVE_PAGE_SIZE;
        found.truncate(LIVE_PAGE_SIZE);
        let next = more.then(|| found[LIVE_PAGE_SIZE - 1].0.to_string());
        let matches = found
            .into_iter()
            .map(|(id, running)| {
                let live = running.live();
                LiveMatch {
                    match_id: id.to_string(),
                    kind: live.kind,
                    elapsed_seconds: u32::try_from(now.saturating_sub(live.started_ms) / 1000)
                        .unwrap_or(u32::MAX),
                    accounts: live
                        .accounts
                        .into_iter()
                        .map(|account| account.map(|account| account.to_string()))
                        .collect(),
                    safe_cells: Some(live.safe_cells),
                    seats: live.seats,
                }
            })
            .collect();
        Ok(LiveMatches { matches, next })
    }
}
fn count(value: usize) -> u32 {
    u32::try_from(value).unwrap_or(u32::MAX)
}
enum Running {
    Duel(Arc<HandleInner>),
    Race(RoundHandle),
}
/// What operators are told about one running match.
pub(super) struct RunningMatch {
    pub kind: LiveMatchKind,
    pub started_ms: u64,
    pub accounts: Vec<Option<Uuid>>,
    pub safe_cells: u16,
    pub seats: Vec<LiveSeat>,
}
impl Running {
    fn live(&self) -> RunningMatch {
        match self {
            Self::Duel(handle) => handle.live(),
            Self::Race(round) => round.live(),
        }
    }
}
impl HandleInner {
    fn live(&self) -> RunningMatch {
        RunningMatch {
            kind: if self.players.iter().any(Option::is_none) {
                LiveMatchKind::Bot
            } else {
                LiveMatchKind::Duel
            },
            started_ms: self.started_ms,
            accounts: self.players.to_vec(),
            safe_cells: self.safe_cells,
            // The summary is plain data, so a writer that panicked cannot leave it half-made.
            seats: self
                .seats
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .to_vec(),
        }
    }
    /// Called by the actor only when the summary changed.
    pub(super) fn share(&self, seats: [LiveSeat; 2]) {
        *self.seats.lock().unwrap_or_else(PoisonError::into_inner) = seats;
    }
    pub(super) fn tx_closed(&self) -> bool {
        self.tx.is_closed()
    }
    pub(super) fn enqueue(&self, event: Event) -> Result<(), OnlineError> {
        let mut last = self.ingress.lock().map_err(|_| OnlineError::Unavailable)?;
        let at = self.clock.now_ms();
        if at < *last {
            return Err(OnlineError::Unavailable);
        }
        // The timestamp and mailbox insertion share one serial admission lock.
        self.tx
            .try_send(Ingress { at, event })
            .map_err(|_| OnlineError::Unavailable)?;
        *last = at;
        Ok(())
    }
}
impl MatchHandle {
    pub fn seat(&self, account: Uuid) -> Result<Seat, OnlineError> {
        match self.0.players.iter().position(|p| *p == Some(account)) {
            Some(0) => Ok(Seat::One),
            Some(1) => Ok(Seat::Two),
            _ => Err(OnlineError::NotMatched),
        }
    }
    pub fn is_bot(&self, seat: Seat) -> bool {
        self.0.players[seat.index()].is_none()
    }
    pub fn id(&self) -> Uuid {
        self.0.id
    }
    pub async fn connect(
        &self,
        authority: ConnectionAuthority,
    ) -> Result<MatchConnection, OnlineError> {
        let index = self
            .0
            .players
            .iter()
            .position(|p| *p == Some(authority.account()))
            .ok_or(OnlineError::NotMatched)?;
        let seat = if index == 0 { Seat::One } else { Seat::Two };
        let (tx, receiver) = mpsc::channel(self.0.outgoing);
        let (reply, response) = oneshot::channel();
        if let Err(error) = self.0.enqueue(Event::Attach {
            authority: authority.clone(),
            seat,
            outgoing: tx,
            reply,
        }) {
            authority.close();
            return Err(error);
        }
        let epoch = match tokio::time::timeout(Duration::from_secs(2), response).await {
            Ok(Ok(Ok(epoch))) => epoch,
            Ok(Ok(Err(error))) => {
                authority.close();
                return Err(error);
            }
            _ => {
                authority.close();
                return Err(OnlineError::Unavailable);
            }
        };
        Ok(MatchConnection {
            handle: self.clone(),
            authority,
            seat,
            epoch,
            receiver,
        })
    }
}
impl MatchConnection {
    pub fn reject(&self, code: OnlineError) -> Result<(), OnlineError> {
        self.handle.0.enqueue(Event::Reject {
            authority: self.authority.clone(),
            seat: self.seat,
            code,
        })
    }
    pub fn epoch(&self) -> u32 {
        self.epoch
    }
    pub fn authority(&self) -> &ConnectionAuthority {
        &self.authority
    }
    pub async fn next(&mut self) -> Option<OnlineEvent> {
        self.receiver.recv().await
    }
    pub fn send(&self, input: OnlineInput) -> Result<(), OnlineError> {
        if input.session_epoch != self.epoch {
            return Err(OnlineError::InvalidEpoch);
        }
        self.handle.0.enqueue(Event::Input {
            authority: self.authority.clone(),
            seat: self.seat,
            input,
        })
    }
}
impl Drop for MatchConnection {
    fn drop(&mut self) {
        self.authority.close();
        let _ = self.handle.0.enqueue(Event::Disconnect {
            account: self.authority.account(),
            token: self.authority.token(),
            seat: self.seat,
            epoch: self.epoch,
        });
    }
}
pub(super) fn enqueue_weak(handle: &Weak<HandleInner>, event: Event) {
    if let Some(handle) = handle.upgrade() {
        let _ = handle.enqueue(event);
    }
}
