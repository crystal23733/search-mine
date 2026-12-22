use crate::{
    domain::{AdminError, live_accounts, live_cursor, name_seats},
    ports::{LiveFeed, ReadModel},
};
use liar_admin_protocol::{LiveMatchesView, LiveRooms, LiveState, LiveStatus, RecoveryState};
use std::sync::Arc;
use std::{collections::HashMap, sync::Mutex};

/// The game server's live state, asked fresh each time. The last time it answered is remembered
/// so an outage can say since when, but its old numbers are never shown as current.
pub struct LiveService {
    feed: Arc<dyn LiveFeed>,
    reads: Arc<dyn ReadModel>,
    last_observed: Mutex<Option<i64>>,
}

impl LiveService {
    pub fn new(feed: Arc<dyn LiveFeed>, reads: Arc<dyn ReadModel>) -> Self {
        Self {
            feed,
            reads,
            last_observed: Mutex::new(None),
        }
    }

    /// Counts only, so it stays open during a recovery.
    pub async fn status(&self) -> LiveStatus {
        let answer = self.feed.snapshot().await;
        let Ok(mut last) = self.last_observed.lock() else {
            return unavailable(None);
        };
        match answer {
            Ok(snapshot) => {
                *last =
                    Some(last.map_or(snapshot.observed_at, |seen| seen.max(snapshot.observed_at)));
                LiveStatus {
                    state: LiveState::Available,
                    observed_at: Some(snapshot.observed_at),
                    snapshot: Some(snapshot),
                }
            }
            Err(_) => unavailable(*last),
        }
    }

    /// Lists name players, so they close during a recovery like every other player lookup.
    pub async fn rooms(&self, after: Option<&str>) -> Result<LiveRooms, AdminError> {
        let after = after.map(live_cursor).transpose()?;
        self.require_active().await?;
        self.feed.rooms(after).await
    }

    pub async fn matches(&self, after: Option<&str>) -> Result<LiveMatchesView, AdminError> {
        let after = after.map(live_cursor).transpose()?;
        self.require_active().await?;
        let page = self.feed.matches(after).await?;
        let accounts = live_accounts(&page)?;
        let names: HashMap<_, _> = if accounts.is_empty() {
            HashMap::new()
        } else {
            self.reads.nicknames(accounts).await?.into_iter().collect()
        };
        name_seats(page, &names)
    }

    async fn require_active(&self) -> Result<(), AdminError> {
        match self.reads.recovery().await? {
            RecoveryState::Active => Ok(()),
            RecoveryState::Quarantined | RecoveryState::Sealed => Err(AdminError::Quarantined),
        }
    }
}

fn unavailable(observed_at: Option<i64>) -> LiveStatus {
    LiveStatus {
        state: LiveState::Unavailable,
        observed_at,
        snapshot: None,
    }
}
