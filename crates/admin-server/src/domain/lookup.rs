use super::{AdminError, nickname_prefix};
use liar_admin_protocol::{MatchPlayer, PlayerKind};
use uuid::Uuid;

/// What an operator typed into the search box.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SearchTerm {
    /// An account or a match. A nickname cannot look like one: it has no dashes and is shorter.
    Id(Uuid),
    NicknamePrefix(String),
}
impl SearchTerm {
    pub fn parse(value: &str) -> Result<Self, AdminError> {
        match Uuid::try_parse(value.trim()) {
            Ok(id) => Ok(Self::Id(id)),
            Err(_) => nickname_prefix(value).map(Self::NicknamePrefix),
        }
    }
}

/// The last row of a page. Both parts are needed because names may repeat.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SearchCursor {
    pub id: Uuid,
    pub nickname_key: String,
}
impl SearchCursor {
    const ID: usize = 36;

    pub fn encode(&self) -> String {
        format!("{}{}", self.id.hyphenated(), self.nickname_key)
    }
    pub fn parse(value: &str) -> Result<Self, AdminError> {
        let (id, key) = value
            .split_at_checked(Self::ID)
            .filter(|(_, key)| (1..=512).contains(&key.len()) && !key.contains('\0'))
            .ok_or(AdminError::Invalid)?;
        Ok(Self {
            id: Uuid::try_parse(id).map_err(|_| AdminError::Invalid)?,
            nickname_key: key.into(),
        })
    }
}

/// Deleting an account removes its row from the match, so the missing seats are filled in.
pub fn fill_seats(participants: i32, mut players: Vec<MatchPlayer>) -> Vec<MatchPlayer> {
    for seat in 0..participants {
        if !players.iter().any(|player| player.seat == seat) {
            players.push(MatchPlayer {
                seat,
                kind: PlayerKind::Deleted,
                account_id: None,
                nickname: None,
                outcome: None,
                opened_safe: None,
                rank: None,
                tied: false,
                forfeited: false,
            });
        }
    }
    players.sort_by_key(|player| player.seat);
    players
}
