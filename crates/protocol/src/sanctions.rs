//! What a player is told when an operator measure keeps them from starting play. Operator
//! identity and notes never appear here: only the kind, the end and the reason code.
use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum RestrictionKind {
    PlaySuspension,
}

/// The same codes operators choose from when they take a measure.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum RestrictionReason {
    OffensiveNickname,
    OffensiveRoomName,
    AbusivePlay,
    CheatingSuspected,
}
impl RestrictionReason {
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
    pub fn parse(value: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|reason| reason.as_str() == value)
    }
}

/// `ends_at` is in seconds since the epoch, and null for a measure without an end.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct AccountRestriction {
    pub kind: RestrictionKind,
    #[ts(type = "number | null")]
    pub ends_at: Option<i64>,
    pub reason: RestrictionReason,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum RestrictedCode {
    AccountRestricted,
}

/// The daily endpoints' 403 body.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct DailyRestricted {
    pub code: RestrictedCode,
    pub restriction: AccountRestriction,
}

pub fn declarations(config: &ts_rs::Config) -> Vec<String> {
    vec![
        RestrictionKind::decl(config),
        RestrictionReason::decl(config),
        AccountRestriction::decl(config),
        RestrictedCode::decl(config),
        DailyRestricted::decl(config),
    ]
}
