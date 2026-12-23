//! Commands to the game server, signed like every other request to its private listener.
use super::ops_client::{OpsClient, unavailable};
use crate::{
    domain::AdminError,
    ports::{Clock, CommandSender, Delivery, PortFuture},
};
use liar_ops_protocol::{
    commands::{COMMANDS_PATH, CommandReceipt, CommandRequest, receipt_path},
    signing::OpsKeys,
};
use reqwest::{Method, StatusCode};
use std::{sync::Arc, time::Duration};
use url::Url;
use uuid::Uuid;

/// Longer than the game server's own limit on a request, so its answer arrives first.
pub const COMMAND_TIMEOUT: Duration = Duration::from_secs(3);

pub struct HttpCommands {
    client: OpsClient,
}

impl HttpCommands {
    pub fn new(
        base: Url,
        keys: impl Into<Arc<OpsKeys>>,
        clock: Arc<dyn Clock>,
    ) -> Result<Self, AdminError> {
        Ok(Self {
            client: OpsClient::new(base, keys.into(), clock, COMMAND_TIMEOUT)?,
        })
    }

    async fn deliver(&self, request: CommandRequest) -> Result<Delivery, AdminError> {
        let body = serde_json::to_vec(&request).map_err(|_| AdminError::Invalid)?;
        let (status, body) = self
            .client
            .exchange(Method::POST, COMMANDS_PATH, body)
            .await?;
        match status {
            StatusCode::OK => {
                let receipt = parse(&body)?;
                if receipt.command_key != request.command_key {
                    return Err(AdminError::LiveUnavailable);
                }
                Ok(Delivery::Done(receipt))
            }
            StatusCode::FORBIDDEN => Ok(Delivery::Forbidden),
            StatusCode::CONFLICT => Ok(Delivery::KeyReused),
            // Refused before the command could touch anything.
            StatusCode::BAD_REQUEST | StatusCode::UNAUTHORIZED | StatusCode::NOT_FOUND => {
                Ok(Delivery::Refused)
            }
            _ => Err(AdminError::LiveUnavailable),
        }
    }

    async fn find(&self, command_key: Uuid) -> Result<Option<CommandReceipt>, AdminError> {
        let (status, body) = self
            .client
            .exchange(Method::GET, &receipt_path(command_key), Vec::new())
            .await?;
        match status {
            StatusCode::OK => parse(&body).map(Some),
            StatusCode::NOT_FOUND => Ok(None),
            _ => Err(AdminError::LiveUnavailable),
        }
    }
}

fn parse(body: &[u8]) -> Result<CommandReceipt, AdminError> {
    serde_json::from_slice(body).map_err(unavailable)
}

impl CommandSender for HttpCommands {
    fn send(&self, request: CommandRequest) -> PortFuture<'_, Delivery> {
        Box::pin(self.deliver(request))
    }
    fn receipt(&self, command_key: Uuid) -> PortFuture<'_, Option<CommandReceipt>> {
        Box::pin(self.find(command_key))
    }
}
