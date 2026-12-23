//! What the private operations listener reports about the running game server.
//! Nothing here reveals a board, a gauge, a lie or an invite code.
use serde::{Deserialize, Serialize};
use ts_rs::TS;

pub const SNAPSHOT_PATH: &str = "/ops/v1/live";
pub const ROOMS_PATH: &str = "/ops/v1/rooms";
pub const MATCHES_PATH: &str = "/ops/v1/matches/live";
/// Rooms or matches per page, in ID order.
pub const LIVE_PAGE_SIZE: usize = 50;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum Admission {
    Open,
    /// A maintenance window is ahead; nothing is closed yet.
    Scheduled,
    /// A maintenance window is under way: running matches go on, nothing new starts.
    Paused,
    /// Shutting down: running matches finish, nothing new starts.
    Draining,
}

/// Counts taken from memory at `observed_at`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct LiveSnapshot {
    #[ts(type = "number")]
    pub observed_at: i64,
    pub ready: bool,
    pub admission: Admission,
    pub duel_matches: u32,
    pub bot_matches: u32,
    pub race_matches: u32,
    /// Multiplayer rounds whose boards and seats are still being prepared.
    pub preparing_races: u32,
    pub connections: u32,
    pub connection_limit: u32,
    /// Players waiting for a quick match.
    pub queued: u32,
    /// One-on-one rooms entered by code; they have no title or host to list.
    pub invite_rooms: u32,
    /// Rooms in any phase but playing.
    pub waiting_rooms: u32,
    pub playing_rooms: u32,
    pub ready_boards: u32,
    pub board_limit: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum LiveRoomPhase {
    Waiting,
    Preparing,
    Countdown,
    Playing,
    Results,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct LiveRoom {
    pub room_id: String,
    pub public: bool,
    pub title: String,
    pub capacity: u8,
    pub members: u8,
    pub phase: LiveRoomPhase,
    pub host_nickname: String,
    /// An operator closed it: it takes no one new and goes once its round is over.
    #[serde(default)]
    pub closing: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct LiveRooms {
    pub rooms: Vec<LiveRoom>,
    /// The last room ID of this page when more follow.
    pub next: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum LiveMatchKind {
    Duel,
    Bot,
    Race,
}

/// Whether a seat is still in its match, as the other seats are told.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum SeatConnection {
    Connected,
    /// Lost its socket and is inside the reconnect grace.
    Reconnecting,
    /// Gave up a multiplayer round; the others play on.
    Left,
}

/// One seat's progress, built only from what its opponents already receive.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct LiveSeat {
    pub opened_safe: u16,
    pub connection: SeatConnection,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct LiveMatch {
    pub match_id: String,
    pub kind: LiveMatchKind,
    pub elapsed_seconds: u32,
    /// Account IDs by seat; a bot's seat is null.
    pub accounts: Vec<Option<String>>,
    /// Safe cells on each board, from the public rules. Absent from older game servers.
    #[serde(default)]
    pub safe_cells: Option<u16>,
    /// By seat, in the order of `accounts`. Empty from older game servers.
    #[serde(default)]
    pub seats: Vec<LiveSeat>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct LiveMatches {
    pub matches: Vec<LiveMatch>,
    pub next: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn wire_shape_is_stable() {
        let room = LiveRoom {
            room_id: "r".into(),
            public: false,
            title: "t".into(),
            capacity: 4,
            members: 2,
            phase: LiveRoomPhase::Countdown,
            host_nickname: "host".into(),
            closing: true,
        };
        assert_eq!(
            serde_json::to_value(&room).unwrap(),
            json!({"room_id": "r", "public": false, "title": "t", "capacity": 4, "members": 2,
                   "phase": "countdown", "host_nickname": "host", "closing": true})
        );
        // The operator stack restarts on its own: a game server from before `closing` lists
        // its rooms as open.
        let older: LiveRoom = serde_json::from_value(json!({"room_id": "r", "public": false,
            "title": "t", "capacity": 4, "members": 2, "phase": "countdown",
            "host_nickname": "host"}))
        .unwrap();
        assert!(!older.closing);
        let game = LiveMatch {
            match_id: "m".into(),
            kind: LiveMatchKind::Bot,
            elapsed_seconds: 61,
            accounts: vec![Some("a".into()), None],
            safe_cells: Some(381),
            seats: vec![
                LiveSeat {
                    opened_safe: 12,
                    connection: SeatConnection::Reconnecting,
                },
                LiveSeat {
                    opened_safe: 0,
                    connection: SeatConnection::Left,
                },
            ],
        };
        assert_eq!(
            serde_json::to_value(&game).unwrap(),
            json!({"match_id": "m", "kind": "bot", "elapsed_seconds": 61, "accounts": ["a", null],
                   "safe_cells": 381,
                   "seats": [{"opened_safe": 12, "connection": "reconnecting"},
                             {"opened_safe": 0, "connection": "left"}]})
        );
        // A game server deployed before #278 sends neither field; the console still reads it.
        let older: LiveMatch = serde_json::from_value(
            json!({"match_id": "m", "kind": "duel", "elapsed_seconds": 1, "accounts": [null, null]}),
        )
        .unwrap();
        assert_eq!((older.safe_cells, older.seats.len()), (None, 0));
        assert_eq!(
            serde_json::to_value(Admission::Draining).unwrap(),
            json!("draining")
        );
    }
}
