//! The running game server as operators see it, read from memory only.
use crate::{
    auth::AuthClock,
    lobby::{BoardPool, LobbyService},
    online::{ConnectionSlots, MatchRegistry, PgResultHealth},
};
use liar_ops_protocol::live::{Admission, LiveMatches, LiveRooms, LiveSnapshot};
use liar_protocol::online::OnlineError;
use std::sync::Arc;
use uuid::Uuid;

/// Reads for the private operations listener. None of them reaches a match actor or the DB.
pub trait LiveSource: Send + Sync {
    fn snapshot(&self) -> Result<LiveSnapshot, OnlineError>;
    fn rooms(&self, after: Option<Uuid>) -> Result<LiveRooms, OnlineError>;
    fn matches(&self, after: Option<Uuid>) -> Result<LiveMatches, OnlineError>;
}

pub struct RuntimeLive {
    pub lobby: Arc<LobbyService>,
    pub registry: Arc<MatchRegistry>,
    pub boards: Arc<BoardPool>,
    pub connections: ConnectionSlots,
    pub connection_limit: usize,
    pub owner: Option<PgResultHealth>,
    pub clock: Arc<dyn AuthClock>,
}

impl LiveSource for RuntimeLive {
    fn snapshot(&self) -> Result<LiveSnapshot, OnlineError> {
        let lobby = self.lobby.live_counts()?;
        let matches = self.registry.live_counts()?;
        let (ready_boards, board_limit) = self.boards.ready();
        let accepting = self.registry.accepting() && !lobby.draining;
        Ok(LiveSnapshot {
            observed_at: self.clock.now(),
            ready: accepting && self.owner.as_ref().is_none_or(PgResultHealth::available),
            admission: if accepting {
                Admission::Open
            } else {
                Admission::Draining
            },
            duel_matches: matches.duel,
            bot_matches: matches.bot,
            race_matches: matches.race,
            preparing_races: matches.preparing,
            connections: count(
                self.connection_limit
                    .saturating_sub(self.connections.available()),
            ),
            connection_limit: count(self.connection_limit),
            queued: lobby.queued,
            invite_rooms: lobby.invite_rooms,
            waiting_rooms: lobby.waiting_rooms,
            playing_rooms: lobby.playing_rooms,
            ready_boards: count(ready_boards),
            board_limit: count(board_limit),
        })
    }

    fn rooms(&self, after: Option<Uuid>) -> Result<LiveRooms, OnlineError> {
        self.lobby.live_rooms(after)
    }

    fn matches(&self, after: Option<Uuid>) -> Result<LiveMatches, OnlineError> {
        self.registry.live_matches(after)
    }
}

fn count(value: usize) -> u32 {
    u32::try_from(value).unwrap_or(u32::MAX)
}

/// Operator measures take a player out of waiting play through the lobby's own leave path.
impl super::PlayWithdrawal for LobbyService {
    fn withdraw(&self, account: Uuid) {
        self.withdraw_before_play(account);
    }
}
