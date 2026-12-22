//! Signed reads from the game server's private operations listener.
use crate::{
    domain::AdminError,
    ports::{Clock, LiveFeed, PortFuture},
};
use liar_ops_protocol::{
    live::{LiveMatches, LiveRooms, LiveSnapshot, MATCHES_PATH, ROOMS_PATH, SNAPSHOT_PATH},
    signing::{OpsKeys, Request},
};
use serde::de::DeserializeOwned;
use std::{sync::Arc, time::Duration};
use url::Url;
use uuid::Uuid;

/// The dashboard waits no longer than this for the game server.
pub const LIVE_TIMEOUT: Duration = Duration::from_secs(2);
/// A full page is far smaller; anything larger is not from a healthy listener.
pub const MAX_LIVE_RESPONSE: usize = 256 * 1024;

pub struct HttpLiveFeed {
    client: reqwest::Client,
    base: Url,
    keys: Arc<OpsKeys>,
    clock: Arc<dyn Clock>,
}

impl HttpLiveFeed {
    /// `base` is the listener's origin, such as `http://ops-listener:3100`.
    pub fn new(base: Url, keys: OpsKeys, clock: Arc<dyn Clock>) -> Result<Self, AdminError> {
        let client = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .no_proxy()
            .connect_timeout(Duration::from_secs(1))
            .timeout(LIVE_TIMEOUT)
            .build()
            .map_err(|_| AdminError::Unavailable)?;
        Ok(Self {
            client,
            base,
            keys: Arc::new(keys),
            clock,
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
        let url = self.base.join(&target).map_err(unavailable)?;
        let signed = self
            .keys
            .sign(
                Request {
                    method: "GET",
                    target: &target,
                    body: b"",
                },
                self.clock.now(),
                &Uuid::new_v4().to_string(),
            )
            .map_err(unavailable)?;
        let mut request = self.client.get(url);
        for (name, value) in signed.headers() {
            request = request.header(name, value);
        }
        let read = async {
            let mut response = request.send().await.map_err(unavailable)?;
            if response.status() != reqwest::StatusCode::OK {
                return Err(AdminError::LiveUnavailable);
            }
            let mut body = Vec::new();
            while let Some(chunk) = response.chunk().await.map_err(unavailable)? {
                if body.len() + chunk.len() > MAX_LIVE_RESPONSE {
                    return Err(AdminError::LiveUnavailable);
                }
                body.extend_from_slice(&chunk);
            }
            serde_json::from_slice(&body).map_err(unavailable)
        };
        // The client limit covers each request; this also covers a body that trickles in.
        tokio::time::timeout(LIVE_TIMEOUT, read)
            .await
            .map_err(unavailable)?
    }
}

fn unavailable<E>(_: E) -> AdminError {
    AdminError::LiveUnavailable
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
