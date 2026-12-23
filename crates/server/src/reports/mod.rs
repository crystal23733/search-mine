//! Player reports: someone a player shared a match or a room with, for a reason code. The room
//! roster lives in the lobby's memory and the results in the database, so each side checks its
//! own facts; the store also keeps duplicates to one and the daily limit. Nothing here acts on
//! a report: operators decide.
mod http;
mod postgres;
mod rate;

pub use crate::results::ResultAuthentication as ReportAuthentication;
pub use crate::rooms::RoomSubject;
pub use http::report_router;
pub use liar_protocol::reports::{ReportRequest, ReportTarget};
pub use postgres::PgReportStore;

use crate::sanctions::SanctionGate;
use liar_protocol::sanctions::{AccountRestriction, RestrictionReason};
use std::{future::Future, pin::Pin, sync::Arc};
use uuid::Uuid;

/// New reports one person may make in a rolling day.
pub const DAILY_LIMIT: i64 = 10;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RosterUnavailable;

/// The lobby's rooms, as far as a report needs them.
pub trait RoomRoster: Send + Sync {
    fn subject(
        &self,
        room: Uuid,
        reporter: Uuid,
        seat: u8,
    ) -> Result<Option<RoomSubject>, RosterUnavailable>;
}

/// What the store is asked to keep.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Submission {
    /// The store finds who held `seat`, and that the reporter played the same saved match.
    Match {
        reporter: Uuid,
        match_id: Uuid,
        seat: u8,
        reason: RestrictionReason,
    },
    /// Already checked against the room: the target and the text members saw.
    Room {
        reporter: Uuid,
        room_id: Uuid,
        target: Uuid,
        reason: RestrictionReason,
        text: String,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Filed {
    /// Kept now, or kept before for the same reporter, target and context.
    Accepted,
    NotFound,
    LimitReached,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StoreUnavailable;

pub type StoreFuture<'a> =
    Pin<Box<dyn Future<Output = Result<Filed, StoreUnavailable>> + Send + 'a>>;

pub trait ReportStore: Send + Sync {
    fn file(&self, submission: Submission) -> StoreFuture<'_>;
}

/// Whether reports are taken in: the policy setting and the operators' switch.
pub trait ReportSwitch: Send + Sync {
    fn accepting(&self) -> bool;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    FeatureDisabled,
    Restricted(AccountRestriction),
    NotFound,
    LimitReached,
    Unavailable,
}

pub struct ReportService {
    store: Arc<dyn ReportStore>,
    roster: Arc<dyn RoomRoster>,
    gate: Arc<dyn SanctionGate>,
    switch: Arc<dyn ReportSwitch>,
}

impl ReportService {
    pub fn new(
        store: Arc<dyn ReportStore>,
        roster: Arc<dyn RoomRoster>,
        gate: Arc<dyn SanctionGate>,
        switch: Arc<dyn ReportSwitch>,
    ) -> Self {
        Self {
            store,
            roster,
            gate,
            switch,
        }
    }

    pub async fn file(&self, reporter: Uuid, request: ReportRequest) -> Result<(), Refusal> {
        if !self.switch.accepting() {
            return Err(Refusal::FeatureDisabled);
        }
        if let Some(restriction) = self
            .gate
            .play_restriction(reporter)
            .await
            .map_err(|_| Refusal::Unavailable)?
        {
            return Err(Refusal::Restricted(restriction));
        }
        let submission = match request.target {
            ReportTarget::Match { match_id, seat } => Submission::Match {
                reporter,
                match_id,
                seat,
                reason: request.reason,
            },
            ReportTarget::Room { room_id, seat } => {
                let subject = self
                    .roster
                    .subject(room_id, reporter, seat)
                    .map_err(|_| Refusal::Unavailable)?
                    .filter(|subject| subject.account != reporter)
                    .ok_or(Refusal::NotFound)?;
                let text = match request.reason {
                    RestrictionReason::OffensiveRoomName if subject.host => subject.title,
                    RestrictionReason::OffensiveNickname => subject.nickname,
                    _ => return Err(Refusal::NotFound),
                };
                Submission::Room {
                    reporter,
                    room_id,
                    target: subject.account,
                    reason: request.reason,
                    text,
                }
            }
        };
        match self.store.file(submission).await {
            Ok(Filed::Accepted) => Ok(()),
            Ok(Filed::NotFound) => Err(Refusal::NotFound),
            Ok(Filed::LimitReached) => Err(Refusal::LimitReached),
            Err(StoreUnavailable) => Err(Refusal::Unavailable),
        }
    }
}

#[cfg(test)]
#[path = "../../tests/unit/reports.rs"]
mod tests;
