//! Room membership and round reservations. I/O and session leases live in the service layer.
mod projection;
use crate::{auth::Nickname, room_code::RoomCode};
use liar_core::game::multiplayer::{MAX_RACE_PLAYERS, MIN_RACE_PLAYERS};
use liar_protocol::rooms::{
    MAX_ROOM_TITLE_BYTES, RoomList, RoomListCursor, RoomOptions, RoomPhase, RoomView,
    RoomVisibility,
};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use uuid::Uuid;

const IDLE_MS: u64 = 600_000;
const PREPARE_MS: u64 = 5_000;
const MAX_EXCLUSIONS: usize = 32;
/// How long a room an operator closed during a round keeps its results up.
const CLOSING_RESULTS_MS: u64 = 60_000;
/// How long a member of a room an operator closed is told so.
const CLOSED_NOTICE_MS: u64 = IDLE_MS;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RoomError {
    Invalid,
    NotFound,
    Forbidden,
    Full,
    Busy,
    Capacity,
    Conflict,
    Stale,
    NotReady,
    /// An operator is closing the room: it takes no one new and starts nothing.
    Closing,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RoomSettings(RoomOptions);

impl RoomSettings {
    pub fn new(title: &str, visibility: RoomVisibility, capacity: u8) -> Result<Self, RoomError> {
        if !(MIN_RACE_PLAYERS..=MAX_RACE_PLAYERS).contains(&usize::from(capacity)) {
            return Err(RoomError::Invalid);
        }
        let title = crate::game_name::normalize(title, 32, MAX_ROOM_TITLE_BYTES)
            .ok_or(RoomError::Invalid)?;
        Ok(Self(RoomOptions {
            title,
            visibility,
            capacity,
        }))
    }
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct RoundKey {
    pub room_id: Uuid,
    pub round_id: Uuid,
    pub generation: u64,
}

// The accounts identify real authentication leases and are never serialized as a room view.
#[derive(Clone, Eq, PartialEq)]
pub struct RoundReservation {
    pub key: RoundKey,
    pub accounts: Vec<Uuid>,
    pub expires_at_ms: u64,
}
impl std::fmt::Debug for RoundReservation {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("RoundReservation")
            .field("key", &self.key)
            .field("seat_count", &self.accounts.len())
            .field("expires_at_ms", &self.expires_at_ms)
            .finish()
    }
}

struct Member {
    account: Uuid,
    seat: u8,
    nickname: Nickname,
    ready: bool,
    round_generation: Option<u64>,
}

enum Phase {
    Waiting,
    Preparing(RoundReservation),
    Countdown(RoundReservation),
    Playing(RoundReservation),
    Results(RoundReservation),
}

struct Room {
    id: Uuid,
    code: RoomCode,
    settings: RoomSettings,
    members: Vec<Member>,
    removed: BTreeSet<Uuid>,
    revision: u64,
    last_change: u64,
    phase: Phase,
    /// Set by an operator; the room closes as soon as no round needs it.
    closing: bool,
    /// When the last round ended, for the time a closing room keeps its results up.
    finished_at: Option<u64>,
}

impl Room {
    fn touch(&mut self, now: u64) {
        self.revision += 1;
        self.last_change = now;
    }

    fn clear_ready(&mut self) {
        for member in &mut self.members {
            member.ready = false;
        }
    }

    fn expires_at(&self) -> Option<u64> {
        if matches!(self.phase, Phase::Playing(_)) {
            None
        } else {
            Some(self.last_change + IDLE_MS)
        }
    }

    fn phase(&self) -> RoomPhase {
        match self.phase {
            Phase::Waiting => RoomPhase::Waiting,
            Phase::Preparing(_) => RoomPhase::Preparing,
            Phase::Countdown(_) => RoomPhase::Countdown,
            Phase::Playing(_) => RoomPhase::Playing,
            Phase::Results(_) => RoomPhase::Results,
        }
    }

    fn accepting(&self) -> bool {
        !matches!(self.phase, Phase::Preparing(_) | Phase::Countdown(_))
            && self.members.len() < usize::from(self.settings.0.capacity)
    }

    fn require_host(&self, caller: Uuid) -> Result<(), RoomError> {
        if self
            .members
            .first()
            .is_some_and(|member| member.account == caller)
        {
            Ok(())
        } else {
            Err(RoomError::Forbidden)
        }
    }

    fn validate_revision(&self, revision: &str) -> Result<(), RoomError> {
        if self.revision.to_string() == revision {
            Ok(())
        } else {
            Err(RoomError::Stale)
        }
    }

    fn next_member_seat(&self) -> Result<u8, RoomError> {
        // A room seat identifies a member. Round seats are allocated from the frozen roster.
        (0..MAX_RACE_PLAYERS as u8)
            .find(|seat| self.members.iter().all(|member| member.seat != *seat))
            .ok_or(RoomError::Full)
    }

    fn reset_preparation(&mut self) {
        if matches!(self.phase, Phase::Preparing(_) | Phase::Countdown(_)) {
            self.phase = Phase::Waiting;
        }
        self.clear_ready();
    }

    /// A closing room goes once no round is counting down or playing in it, and a round's
    /// results have been up for a minute.
    fn closes(&self, now: u64) -> bool {
        self.closing
            && match self.phase {
                Phase::Waiting | Phase::Preparing(_) => true,
                Phase::Results(_) => self
                    .finished_at
                    .is_some_and(|at| now >= at.saturating_add(CLOSING_RESULTS_MS)),
                Phase::Countdown(_) | Phase::Playing(_) => false,
            }
    }

    fn require_open(&self) -> Result<(), RoomError> {
        if self.closing {
            Err(RoomError::Closing)
        } else {
            Ok(())
        }
    }
}

/// A room member as the other members see them, for a report.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RoomSubject {
    pub account: Uuid,
    pub nickname: String,
    /// The host chose the room's name.
    pub host: bool,
    pub title: String,
}

pub struct RoomPolicy {
    rooms: BTreeMap<Uuid, Room>,
    membership: HashMap<Uuid, Uuid>,
    /// Members of rooms an operator closed, until they are told or the notice lapses.
    closed: HashMap<Uuid, u64>,
    capacity: usize,
    generation: u64,
    now: u64,
}

impl RoomPolicy {
    pub fn new(capacity: usize) -> Result<Self, RoomError> {
        if !(1..=4096).contains(&capacity) {
            return Err(RoomError::Capacity);
        }
        Ok(Self {
            rooms: BTreeMap::new(),
            membership: HashMap::new(),
            closed: HashMap::new(),
            capacity,
            generation: 0,
            now: 0,
        })
    }

    pub fn advance(&mut self, now: u64) -> Result<(), RoomError> {
        if now < self.now || now.checked_add(IDLE_MS).is_none() {
            return Err(RoomError::Invalid);
        }
        self.now = now;
        let membership = &mut self.membership;
        let closed = &mut self.closed;
        closed.retain(|_, until| now < *until);
        let limit = self.capacity;
        self.rooms.retain(|_, room| {
            if room.closes(now) {
                for member in &room.members {
                    membership.remove(&member.account);
                    // Bounded like the rooms: past that, a member is simply not told.
                    if closed.len() < limit || closed.contains_key(&member.account) {
                        closed.insert(member.account, now.saturating_add(CLOSED_NOTICE_MS));
                    }
                }
                return false;
            }
            if room.expires_at().is_some_and(|at| now >= at) {
                for member in &room.members {
                    membership.remove(&member.account);
                }
                return false;
            }
            if matches!(&room.phase, Phase::Preparing(prepared) if now >= prepared.expires_at_ms) {
                room.phase = Phase::Waiting;
                room.clear_ready();
                room.revision += 1;
            }
            true
        });
        Ok(())
    }

    pub fn status(&mut self, caller: Uuid, now: u64) -> Result<Option<RoomView>, RoomError> {
        self.advance(now)?;
        Ok(self.current(caller))
    }

    pub(crate) fn current(&self, caller: Uuid) -> Option<RoomView> {
        self.membership
            .get(&caller)
            .and_then(|id| self.rooms.get(id))
            .map(|room| room.view(caller))
    }

    pub(crate) fn contains(&self, account: Uuid) -> bool {
        self.membership.contains_key(&account)
    }

    pub(crate) fn members(&self) -> usize {
        self.membership.len()
    }

    pub(crate) fn has_room(&self, id: Uuid) -> bool {
        self.rooms.contains_key(&id)
    }

    pub(crate) fn preparation(&self, account: Uuid) -> Option<RoundReservation> {
        let room = self.rooms.get(self.membership.get(&account)?)?;
        match &room.phase {
            Phase::Preparing(reservation) => Some(reservation.clone()),
            _ => None,
        }
    }

    pub(crate) fn is_preparing(&self, key: RoundKey) -> bool {
        self.rooms.get(&key.room_id).is_some_and(
            |room| matches!(&room.phase, Phase::Preparing(reservation) if reservation.key == key),
        )
    }

    pub(crate) fn names(&self, reservation: &RoundReservation) -> Option<Vec<Nickname>> {
        let room = self.rooms.get(&reservation.key.room_id)?;
        reservation
            .accounts
            .iter()
            .map(|account| {
                room.members
                    .iter()
                    .find(|member| member.account == *account)
                    .map(|member| member.nickname.clone())
            })
            .collect()
    }

    pub(crate) fn round_member(&self, key: RoundKey, account: Uuid) -> bool {
        self.rooms.get(&key.room_id).is_some_and(|room| {
            matches!(&room.phase, Phase::Countdown(round) | Phase::Playing(round) if round.key == key)
                && room.members.iter().any(|member| member.account == account && member.round_generation == Some(key.generation))
        })
    }

    pub(crate) fn result_names(&self, key: RoundKey) -> Option<Vec<Option<String>>> {
        let room = self.rooms.get(&key.room_id)?;
        let Phase::Results(round) = &room.phase else {
            return None;
        };
        if round.key != key {
            return None;
        }
        Some(
            round
                .accounts
                .iter()
                .map(|account| {
                    room.members
                        .iter()
                        .find(|member| {
                            member.account == *account
                                && member.round_generation == Some(key.generation)
                        })
                        .map(|member| member.nickname.as_str().to_owned())
                })
                .collect(),
        )
    }

    pub fn list(
        &mut self,
        cursor: Option<&RoomListCursor>,
        now: u64,
    ) -> Result<RoomList, RoomError> {
        self.advance(now)?;
        projection::list(self.rooms.values(), cursor)
    }

    /// For operators: reads only, so a page never moves the room clock.
    pub fn live_page(&self, after: Option<Uuid>) -> liar_ops_protocol::live::LiveRooms {
        projection::live_page(&self.rooms, after)
    }

    pub fn live_counts(&self) -> (u32, u32) {
        projection::live_counts(self.rooms.values())
    }

    /// The member at `seat` of room `id` when `reporter` is a member of it too. Reads only,
    /// like the operator pages.
    pub fn report_subject(&self, id: Uuid, reporter: Uuid, seat: u8) -> Option<RoomSubject> {
        if self.membership.get(&reporter) != Some(&id) {
            return None;
        }
        let room = self.rooms.get(&id)?;
        let member = room.members.iter().find(|member| member.seat == seat)?;
        Some(RoomSubject {
            account: member.account,
            nickname: member.nickname.as_str().to_owned(),
            host: room
                .members
                .first()
                .is_some_and(|host| host.account == member.account),
            title: room.settings.0.title.clone(),
        })
    }

    /// An operator's close: None when there is no such room, false when it is closing already.
    /// A room without a round in it closes now; otherwise it closes after its round.
    pub fn close_by_operator(&mut self, id: Uuid, now: u64) -> Option<bool> {
        let now = now.max(self.now);
        let _ = self.advance(now);
        let room = self.rooms.get_mut(&id)?;
        if room.closing {
            return Some(false);
        }
        room.closing = true;
        room.revision += 1;
        let _ = self.advance(now);
        Some(true)
    }

    /// Names the room after its host, as a host's own settings change would: readiness is
    /// cleared and a round in preparation is called off. A round already counting down or
    /// playing goes on. None when there is no such room, false when the name is already that.
    pub fn reset_name(&mut self, id: Uuid, now: u64) -> Option<bool> {
        let now = now.max(self.now);
        let _ = self.advance(now);
        let room = self.rooms.get_mut(&id)?;
        let current = &room.settings.0;
        // A nickname meets the room name rules with room to spare.
        let Ok(settings) = RoomSettings::new(
            room.members[0].nickname.as_str(),
            current.visibility,
            current.capacity,
        ) else {
            return Some(false);
        };
        if room.settings == settings {
            return Some(false);
        }
        room.settings = settings;
        if !matches!(room.phase, Phase::Countdown(_) | Phase::Playing(_)) {
            room.reset_preparation();
        }
        room.touch(now);
        Some(true)
    }

    /// Whether `account` was in a room an operator closed and has not been told yet. Telling
    /// clears it.
    pub fn take_closed_notice(&mut self, account: Uuid, now: u64) -> bool {
        self.closed
            .remove(&account)
            .is_some_and(|until| now.max(self.now) < until)
    }

    pub fn create(
        &mut self,
        caller: Uuid,
        nickname: Nickname,
        id: Uuid,
        code: RoomCode,
        settings: RoomSettings,
        now: u64,
    ) -> Result<RoomView, RoomError> {
        self.advance(now)?;
        if caller.is_nil() || id.is_nil() {
            return Err(RoomError::Invalid);
        }
        if self.membership.contains_key(&caller) {
            return Err(RoomError::Busy);
        }
        if self.rooms.contains_key(&id) || self.rooms.values().any(|room| room.code == code) {
            return Err(RoomError::Conflict);
        }
        self.check_capacity()?;
        let room = Room {
            id,
            code,
            settings,
            members: vec![Member {
                account: caller,
                seat: 0,
                nickname,
                ready: false,
                round_generation: None,
            }],
            removed: BTreeSet::new(),
            revision: 1,
            last_change: now,
            phase: Phase::Waiting,
            closing: false,
            finished_at: None,
        };
        let view = room.view(caller);
        self.closed.remove(&caller);
        self.membership.insert(caller, id);
        self.rooms.insert(id, room);
        Ok(view)
    }

    pub fn join_public(
        &mut self,
        caller: Uuid,
        nickname: Nickname,
        id: Uuid,
        now: u64,
    ) -> Result<RoomView, RoomError> {
        self.advance(now)?;
        if self
            .rooms
            .get(&id)
            .is_none_or(|room| room.settings.0.visibility != RoomVisibility::Public)
        {
            return Err(RoomError::NotFound);
        }
        self.join(caller, nickname, id, now)
    }

    pub fn join_invite(
        &mut self,
        caller: Uuid,
        nickname: Nickname,
        code: RoomCode,
        now: u64,
    ) -> Result<RoomView, RoomError> {
        self.advance(now)?;
        let id = self
            .rooms
            .values()
            .find(|room| room.code == code)
            .map(|room| room.id)
            .ok_or(RoomError::NotFound)?;
        self.join(caller, nickname, id, now)
    }

    fn join(
        &mut self,
        caller: Uuid,
        nickname: Nickname,
        id: Uuid,
        now: u64,
    ) -> Result<RoomView, RoomError> {
        if caller.is_nil() {
            return Err(RoomError::Invalid);
        }
        let room = self.rooms.get(&id).ok_or(RoomError::NotFound)?;
        if room.removed.contains(&caller) {
            return Err(RoomError::NotFound);
        }
        if let Some(&current) = self.membership.get(&caller) {
            return if current == id {
                Ok(room.view(caller))
            } else {
                Err(RoomError::Busy)
            };
        }
        // A room an operator is closing is as good as gone to anyone outside it.
        if room.closing {
            return Err(RoomError::NotFound);
        }
        if matches!(room.phase, Phase::Preparing(_) | Phase::Countdown(_)) {
            return Err(RoomError::Busy);
        }
        if !room.accepting() {
            return Err(RoomError::Full);
        }
        let seat = room.next_member_seat()?;
        self.check_capacity()?;
        let room = self.rooms.get_mut(&id).ok_or(RoomError::NotFound)?;
        room.members.push(Member {
            account: caller,
            seat,
            nickname,
            ready: false,
            round_generation: None,
        });
        room.clear_ready();
        room.touch(now);
        self.closed.remove(&caller);
        self.membership.insert(caller, id);
        Ok(room.view(caller))
    }

    pub fn ready(
        &mut self,
        caller: Uuid,
        id: Uuid,
        revision: &str,
        ready: bool,
        now: u64,
    ) -> Result<RoomView, RoomError> {
        self.advance(now)?;
        let room = self.member_room(caller, id, revision)?;
        room.require_open()?;
        if matches!(room.phase, Phase::Playing(_) | Phase::Countdown(_))
            || ready && matches!(room.phase, Phase::Preparing(_))
        {
            return Err(RoomError::Busy);
        }
        if matches!(room.phase, Phase::Preparing(_)) {
            room.reset_preparation();
            room.touch(now);
        } else {
            let member = room
                .members
                .iter_mut()
                .find(|member| member.account == caller)
                .ok_or(RoomError::NotFound)?;
            if member.ready != ready {
                member.ready = ready;
                if matches!(room.phase, Phase::Results(_)) {
                    room.phase = Phase::Waiting;
                }
                room.touch(now);
            }
        }
        Ok(room.view(caller))
    }

    pub fn configure(
        &mut self,
        caller: Uuid,
        id: Uuid,
        revision: &str,
        settings: RoomSettings,
        now: u64,
    ) -> Result<RoomView, RoomError> {
        self.advance(now)?;
        let room = self.member_room(caller, id, revision)?;
        room.require_open()?;
        room.require_host(caller)?;
        if !matches!(room.phase, Phase::Waiting | Phase::Results(_)) {
            return Err(RoomError::Busy);
        }
        if usize::from(settings.0.capacity) < room.members.len() {
            return Err(RoomError::Full);
        }
        if room.settings != settings {
            room.settings = settings;
            room.clear_ready();
            room.touch(now);
        }
        Ok(room.view(caller))
    }

    pub fn kick(
        &mut self,
        caller: Uuid,
        id: Uuid,
        revision: &str,
        seat: u8,
        now: u64,
    ) -> Result<RoomView, RoomError> {
        self.advance(now)?;
        let room = self.member_room(caller, id, revision)?;
        room.require_open()?;
        room.require_host(caller)?;
        if !matches!(room.phase, Phase::Waiting | Phase::Results(_)) {
            return Err(RoomError::Busy);
        }
        let target = room
            .members
            .iter()
            .find(|member| member.seat == seat)
            .ok_or(RoomError::NotFound)?
            .account;
        if target == caller {
            return Err(RoomError::Forbidden);
        }
        if room.removed.len() >= MAX_EXCLUSIONS {
            return Err(RoomError::Capacity);
        }
        room.removed.insert(target);
        room.members.retain(|member| member.account != target);
        room.clear_ready();
        room.touch(now);
        let view = room.view(caller);
        self.membership.remove(&target);
        Ok(view)
    }

    pub fn leave(
        &mut self,
        caller: Uuid,
        id: Uuid,
        revision: &str,
        now: u64,
    ) -> Result<(), RoomError> {
        self.advance(now)?;
        self.member_room(caller, id, revision)?;
        self.evict(caller, now);
        Ok(())
    }

    /// Closes every room without a round; rooms preparing, playing or showing results stay.
    pub fn close_waiting(&mut self) {
        let membership = &mut self.membership;
        self.rooms.retain(|_, room| {
            if !matches!(room.phase, Phase::Waiting) {
                return true;
            }
            for member in &room.members {
                membership.remove(&member.account);
            }
            false
        });
    }

    /// Takes an account out of a room whose round has not started, as if it had left. A room
    /// that is playing or showing results keeps the account, so a running round is not touched.
    pub fn withdraw_before_play(&mut self, account: Uuid, now: u64) -> bool {
        let before_play = self
            .membership
            .get(&account)
            .and_then(|id| self.rooms.get(id))
            .is_some_and(|room| {
                matches!(
                    room.phase,
                    Phase::Waiting | Phase::Preparing(_) | Phase::Countdown(_)
                )
            });
        if before_play {
            self.evict(account, now);
        }
        before_play
    }

    pub(crate) fn evict(&mut self, caller: Uuid, now: u64) {
        let Some(id) = self.membership.remove(&caller) else {
            return;
        };
        let Some(room) = self.rooms.get_mut(&id) else {
            return;
        };
        room.members.retain(|member| member.account != caller);
        room.reset_preparation();
        room.touch(now);
        if room.members.is_empty() {
            self.rooms.remove(&id);
        }
    }

    pub fn start(
        &mut self,
        caller: Uuid,
        id: Uuid,
        revision: &str,
        round_id: Uuid,
        now: u64,
    ) -> Result<RoundReservation, RoomError> {
        self.advance(now)?;
        if round_id.is_nil() {
            return Err(RoomError::Invalid);
        }
        let generation = self.generation.checked_add(1).ok_or(RoomError::Capacity)?;
        let room = self.member_room(caller, id, revision)?;
        room.require_open()?;
        room.require_host(caller)?;
        if !matches!(room.phase, Phase::Waiting) {
            return Err(RoomError::Busy);
        }
        if room.members.len() < MIN_RACE_PLAYERS || room.members.iter().any(|member| !member.ready)
        {
            return Err(RoomError::NotReady);
        }
        let reservation = RoundReservation {
            key: RoundKey {
                room_id: id,
                round_id,
                generation,
            },
            accounts: room.members.iter().map(|member| member.account).collect(),
            expires_at_ms: now + PREPARE_MS,
        };
        room.phase = Phase::Preparing(reservation.clone());
        room.touch(now);
        self.generation = generation;
        Ok(reservation)
    }

    pub fn admit(&mut self, key: RoundKey, now: u64) -> Result<(), RoomError> {
        self.advance(now)?;
        let room = self.rooms.get_mut(&key.room_id).ok_or(RoomError::Stale)?;
        let Phase::Preparing(prepared) = &room.phase else {
            return Err(RoomError::Stale);
        };
        if prepared.key != key {
            return Err(RoomError::Stale);
        }
        room.phase = Phase::Countdown(prepared.clone());
        for member in &mut room.members {
            member.round_generation = Some(key.generation);
        }
        room.clear_ready();
        room.touch(now);
        Ok(())
    }

    pub fn begin_round(&mut self, key: RoundKey, now: u64) -> Result<(), RoomError> {
        self.advance(now)?;
        let room = self.countdown_room(key)?;
        let Phase::Countdown(round) = &room.phase else {
            return Err(RoomError::Stale);
        };
        room.phase = Phase::Playing(round.clone());
        room.revision += 1;
        Ok(())
    }

    pub fn cancel_countdown(&mut self, key: RoundKey, now: u64) -> Result<(), RoomError> {
        self.advance(now)?;
        let room = self.countdown_room(key)?;
        room.reset_preparation();
        room.revision += 1;
        Ok(())
    }

    fn countdown_room(&mut self, key: RoundKey) -> Result<&mut Room, RoomError> {
        let room = self.rooms.get_mut(&key.room_id).ok_or(RoomError::Stale)?;
        if matches!(&room.phase, Phase::Countdown(round) if round.key == key) {
            Ok(room)
        } else {
            Err(RoomError::Stale)
        }
    }

    pub fn fail_preparation(&mut self, key: RoundKey, now: u64) -> Result<(), RoomError> {
        self.advance(now)?;
        let room = self.rooms.get_mut(&key.room_id).ok_or(RoomError::Stale)?;
        if !matches!(&room.phase, Phase::Preparing(prepared) if prepared.key == key) {
            return Err(RoomError::Stale);
        }
        room.reset_preparation();
        room.revision += 1;
        Ok(())
    }

    pub fn finish(&mut self, key: RoundKey, now: u64) -> Result<(), RoomError> {
        self.advance(now)?;
        let room = self.rooms.get_mut(&key.room_id).ok_or(RoomError::Stale)?;
        let Phase::Playing(round) = &room.phase else {
            return Err(RoomError::Stale);
        };
        if round.key != key {
            return Err(RoomError::Stale);
        }
        room.phase = Phase::Results(round.clone());
        room.finished_at = Some(now);
        room.clear_ready();
        room.touch(now);
        Ok(())
    }

    fn member_room(
        &mut self,
        caller: Uuid,
        id: Uuid,
        revision: &str,
    ) -> Result<&mut Room, RoomError> {
        if self.membership.get(&caller) != Some(&id) {
            return Err(RoomError::NotFound);
        }
        let room = self.rooms.get_mut(&id).ok_or(RoomError::NotFound)?;
        room.validate_revision(revision)?;
        Ok(room)
    }

    fn check_capacity(&self) -> Result<(), RoomError> {
        if self.membership.len() >= self.capacity {
            Err(RoomError::Capacity)
        } else {
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn results_resolve_only_current_members_of_the_finished_generation() {
        let mut policy = RoomPolicy::new(4).unwrap();
        let host = Uuid::from_u128(1);
        let guest = Uuid::from_u128(2);
        let room = Uuid::from_u128(3);
        let round = Uuid::from_u128(4);
        policy
            .create(
                host,
                Nickname::parse("Host player").unwrap(),
                room,
                RoomCode::parse("ABCD2345").unwrap(),
                RoomSettings::new("Test room", RoomVisibility::Public, 4).unwrap(),
                0,
            )
            .unwrap();
        let joined = policy
            .join_public(guest, Nickname::parse("Guest player").unwrap(), room, 0)
            .unwrap();
        let ready = policy.ready(host, room, &joined.revision, true, 1).unwrap();
        let ready = policy.ready(guest, room, &ready.revision, true, 1).unwrap();
        let key = policy
            .start(host, room, &ready.revision, round, 1)
            .unwrap()
            .key;
        policy.admit(key, 2).unwrap();
        policy.begin_round(key, 2).unwrap();
        assert!(policy.result_names(key).is_none());

        policy.finish(key, 3).unwrap();
        assert_eq!(
            policy.result_names(key),
            Some(vec![
                Some("Host player".into()),
                Some("Guest player".into())
            ])
        );
        let mut outdated = key;
        outdated.round_id = Uuid::from_u128(5);
        assert!(policy.result_names(outdated).is_none());

        let finished = policy.status(guest, 3).unwrap().unwrap();
        policy.leave(guest, room, &finished.revision, 4).unwrap();
        let rejoined = policy
            .join_public(guest, Nickname::parse("Guest renamed").unwrap(), room, 4)
            .unwrap();
        assert!(rejoined.round.is_none());
        assert_eq!(
            policy.result_names(key),
            Some(vec![Some("Host player".into()), None])
        );
    }
}
