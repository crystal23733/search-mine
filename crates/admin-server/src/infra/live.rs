//! Signed reads from the game server's private operations listener.
use super::ops_client::{OpsClient, unavailable};
use crate::{
    domain::AdminError,
    ports::{Clock, LiveFeed, PortFuture},
};
use liar_ops_protocol::{
    live::{LiveMatches, LiveRooms, LiveSnapshot, MATCHES_PATH, ROOMS_PATH, SNAPSHOT_PATH},
    signing::OpsKeys,
};
use reqwest::{Method, StatusCode};
use serde::de::DeserializeOwned;
use std::{sync::Arc, time::Duration};
use url::Url;
use uuid::Uuid;

/// The dashboard waits no longer than this for the game server.
pub const LIVE_TIMEOUT: Duration = Duration::from_secs(2);
/// A full page is far smaller; anything larger is not from a healthy listener.
pub const MAX_LIVE_RESPONSE: usize = super::ops_client::MAX_OPS_RESPONSE;

pub struct HttpLiveFeed {
    client: OpsClient,
}

impl HttpLiveFeed {
    /// `base` is the listener's origin, such as `http://ops-listener:3100`.
    pub fn new(
        base: Url,
        keys: impl Into<Arc<OpsKeys>>,
        clock: Arc<dyn Clock>,
    ) -> Result<Self, AdminError> {
        Ok(Self {
            client: OpsClient::new(base, keys.into(), clock, LIVE_TIMEOUT)?,
        })
    }

    async fn get<T: DeserializeOwned>(
        &self,
        path: &str,
        after: Option<Uuid>,
    ) -> Result<T, AdminError> {
        let target = match after {
            Some(after) => format!("{path}?cursor={after}"),
            None => path.to_owned(),
        };
        let (status, body) = self
            .client
            .exchange(Method::GET, &target, Vec::new())
            .await?;
        if status != StatusCode::OK {
            return Err(AdminError::LiveUnavailable);
        }
        serde_json::from_slice(&body).map_err(unavailable)
    }
}

impl LiveFeed for HttpLiveFeed {
    fn snapshot(&self) -> PortFuture<'_, LiveSnapshot> {
        Box::pin(self.get(SNAPSHOT_PATH, None))
    }
    fn rooms(&self, after: Option<Uuid>) -> PortFuture<'_, LiveRooms> {
        Box::pin(self.get(ROOMS_PATH, after))
    }
    fn matches(&self, after: Option<Uuid>) -> PortFuture<'_, LiveMatches> {
        Box::pin(self.get(MATCHES_PATH, after))
    }
}
