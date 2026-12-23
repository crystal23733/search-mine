//! Signed requests to the game server's private operations listener.
use crate::{domain::AdminError, ports::Clock};
use liar_ops_protocol::signing::{OpsKeys, Request};
use reqwest::{Method, StatusCode, header};
use std::{sync::Arc, time::Duration};
use url::Url;
use uuid::Uuid;

/// A full page is far smaller; anything larger is not from a healthy listener.
pub const MAX_OPS_RESPONSE: usize = 256 * 1024;

pub(super) struct OpsClient {
    client: reqwest::Client,
    base: Url,
    keys: Arc<OpsKeys>,
    clock: Arc<dyn Clock>,
    timeout: Duration,
}

impl OpsClient {
    /// `base` is the listener's origin, such as `http://ops-listener:3100`.
    pub(super) fn new(
        base: Url,
        keys: Arc<OpsKeys>,
        clock: Arc<dyn Clock>,
        timeout: Duration,
    ) -> Result<Self, AdminError> {
        let client = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .no_proxy()
            .connect_timeout(Duration::from_secs(1))
            .timeout(timeout)
            .build()
            .map_err(|_| AdminError::Unavailable)?;
        Ok(Self {
            client,
            base,
            keys,
            clock,
            timeout,
        })
    }

    /// The status and body of one signed request. No answer, a slow or oversized one, is
    /// `LiveUnavailable`.
    pub(super) async fn exchange(
        &self,
        method: Method,
        target: &str,
        body: Vec<u8>,
    ) -> Result<(StatusCode, Vec<u8>), AdminError> {
        let url = self.base.join(target).map_err(unavailable)?;
        let signed = self
            .keys
            .sign(
                Request {
                    method: method.as_str(),
                    target,
                    body: &body,
                },
                self.clock.now(),
                &Uuid::new_v4().to_string(),
            )
            .map_err(unavailable)?;
        let mut request = self.client.request(method, url);
        for (name, value) in signed.headers() {
            request = request.header(name, value);
        }
        if !body.is_empty() {
            request = request
                .header(header::CONTENT_TYPE, "application/json")
                .body(body);
        }
        let read = async {
            let mut response = request.send().await.map_err(unavailable)?;
            let status = response.status();
            let mut body = Vec::new();
            while let Some(chunk) = response.chunk().await.map_err(unavailable)? {
                if body.len() + chunk.len() > MAX_OPS_RESPONSE {
                    return Err(AdminError::LiveUnavailable);
                }
                body.extend_from_slice(&chunk);
            }
            Ok((status, body))
        };
        // The client limit covers each request; this also covers a body that trickles in.
        tokio::time::timeout(self.timeout, read)
            .await
            .map_err(unavailable)?
    }
}

pub(super) fn unavailable<E>(_: E) -> AdminError {
    AdminError::LiveUnavailable
}
