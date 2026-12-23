//! A player's report of someone they played or shared a room with. Players know each other
//! only by seat, so a report names a context and a seat; the server finds the account and the
//! text that was shown. It carries no free text.
use crate::sanctions::{AccountRestriction, RestrictionReason};
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use uuid::Uuid;

pub const REPORT_PROTOCOL_VERSION: u16 = 1;
pub const MAX_REPORT_BYTES: usize = 512;
/// Seats run from 0 to 3 in every room and match.
const SEATS: u8 = 4;

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum ReportContext {
    /// A saved result: the seat is the one in that match or round.
    Match { match_id: String, seat: u8 },
    /// A multiplayer room both are in now: the seat is the member's.
    Room { room_id: String, seat: u8 },
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize, TS)]
#[serde(deny_unknown_fields)]
pub struct ReportInput {
    pub v: u16,
    pub context: ReportContext,
    pub reason: RestrictionReason,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ReportTarget {
    Match { match_id: Uuid, seat: u8 },
    Room { room_id: Uuid, seat: u8 },
}

/// A checked report: canonical ids, a seat that can exist, a reason that fits the context.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ReportRequest {
    pub target: ReportTarget,
    pub reason: RestrictionReason,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum ReportError {
    Malformed,
    UnsupportedVersion,
    Unauthorized,
    Forbidden,
    NotFound,
    /// Ten new reports in the last day.
    ReportLimit,
    RateLimited,
    FeatureDisabled,
    Unavailable,
    AccountRestricted,
}

/// The answer to a received report, new or repeated alike.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize, TS)]
pub struct ReportAccepted {
    pub v: u16,
}

/// The 403 body for a reporter kept from play.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize, TS)]
pub struct ReportRestricted {
    pub error: ReportError,
    pub restriction: AccountRestriction,
}

pub fn decode_report(body: &[u8]) -> Result<ReportRequest, ReportError> {
    if body.len() > MAX_REPORT_BYTES {
        return Err(ReportError::Malformed);
    }
    let input: ReportInput = serde_json::from_slice(body).map_err(|_| ReportError::Malformed)?;
    if input.v != REPORT_PROTOCOL_VERSION {
        return Err(ReportError::UnsupportedVersion);
    }
    let target = match input.context {
        ReportContext::Match { match_id, seat } => ReportTarget::Match {
            match_id: id(&match_id)?,
            seat: seat_of(seat)?,
        },
        ReportContext::Room { room_id, seat } => ReportTarget::Room {
            room_id: id(&room_id)?,
            seat: seat_of(seat)?,
        },
    };
    use RestrictionReason::*;
    let fits = match target {
        // What members see while waiting: names, not play.
        ReportTarget::Room { .. } => matches!(input.reason, OffensiveNickname | OffensiveRoomName),
        // A match has no room name of its own.
        ReportTarget::Match { .. } => input.reason != OffensiveRoomName,
    };
    if !fits {
        return Err(ReportError::Malformed);
    }
    Ok(ReportRequest {
        target,
        reason: input.reason,
    })
}

fn id(value: &str) -> Result<Uuid, ReportError> {
    Uuid::parse_str(value)
        .ok()
        .filter(|id| !id.is_nil() && id.to_string() == value)
        .ok_or(ReportError::Malformed)
}

fn seat_of(seat: u8) -> Result<u8, ReportError> {
    if seat < SEATS {
        Ok(seat)
    } else {
        Err(ReportError::Malformed)
    }
}

pub fn declarations(config: &ts_rs::Config) -> Vec<String> {
    vec![
        ReportContext::decl(config),
        ReportInput::decl(config),
        ReportError::decl(config),
        ReportAccepted::decl(config),
        ReportRestricted::decl(config),
    ]
}
