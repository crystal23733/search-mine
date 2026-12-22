//! Whether an operator measure keeps an account from starting play right now. Every way into
//! play asks this on each request; nothing is cached, so a lift or an end applies at once.
use liar_protocol::sanctions::{AccountRestriction, RestrictionKind, RestrictionReason};
use sqlx::{PgPool, Row};
use std::{future::Future, pin::Pin, time::Duration};
use uuid::Uuid;

const GATE_LIMIT: Duration = Duration::from_secs(1);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GateUnavailable;

pub type GateFuture<'a> =
    Pin<Box<dyn Future<Output = Result<Option<AccountRestriction>, GateUnavailable>> + Send + 'a>>;

/// A required dependency of every entry into play: there is no default that lets play through.
pub trait SanctionGate: Send + Sync {
    /// The play suspension that ends last, when one applies now.
    fn play_restriction(&self, account: Uuid) -> GateFuture<'_>;
}

pub struct PgSanctionGate {
    pool: PgPool,
}
impl PgSanctionGate {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}
impl SanctionGate for PgSanctionGate {
    fn play_restriction(&self, account: Uuid) -> GateFuture<'_> {
        Box::pin(async move {
            let read = sqlx::query(
                "SELECT reason_code, floor(EXTRACT(EPOCH FROM ends_at))::bigint AS ends_at
                 FROM account_sanctions
                 WHERE account_id=$1 AND kind='play_suspension' AND lifted_at IS NULL
                   AND (ends_at IS NULL OR ends_at > now())
                 ORDER BY ends_at DESC NULLS FIRST LIMIT 1",
            )
            .bind(account)
            .fetch_optional(&self.pool);
            let row = match tokio::time::timeout(GATE_LIMIT, read).await {
                Ok(Ok(row)) => row,
                _ => return Err(GateUnavailable),
            };
            let Some(row) = row else {
                return Ok(None);
            };
            let reason: String = row.try_get("reason_code").map_err(|_| GateUnavailable)?;
            Ok(Some(AccountRestriction {
                kind: RestrictionKind::PlaySuspension,
                ends_at: row.try_get("ends_at").map_err(|_| GateUnavailable)?,
                reason: RestrictionReason::parse(&reason).ok_or(GateUnavailable)?,
            }))
        })
    }
}
