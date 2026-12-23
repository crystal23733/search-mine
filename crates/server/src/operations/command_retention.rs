//! Removes receipts a week old, player reports 90 days after they were made, and measures,
//! notices and maintenance windows a year after they stopped applying (a window goes with its
//! notice).
use crate::events::{EventRetentionStore, EventStoreError, RetentionBatch, RetentionFuture};
use sqlx::PgPool;
use std::time::Duration;

/// Per table and cycle, so one batch stays within the shared retention limit.
const BATCH: i64 = 100;

pub struct PgCommandRetention {
    pool: PgPool,
}
impl PgCommandRetention {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}
impl EventRetentionStore for PgCommandRetention {
    fn reap(&self, allowance: Duration) -> RetentionFuture<'_> {
        Box::pin(async move {
            if allowance.is_zero() || allowance > Duration::from_secs(2) {
                return Err(EventStoreError::Invalid);
            }
            let work = async {
                let (deleted, has_more): (i64, bool) = sqlx::query_as(
                    "WITH receipts AS (
                       DELETE FROM ops_command_receipts WHERE command_key IN (
                         SELECT command_key FROM ops_command_receipts
                         WHERE accepted_at < now() - interval '7 days'
                         ORDER BY accepted_at LIMIT $1)
                       RETURNING 1),
                     sanctions AS (
                       DELETE FROM account_sanctions WHERE id IN (
                         SELECT id FROM account_sanctions
                         WHERE LEAST(lifted_at, ends_at) < now() - interval '1 year'
                         ORDER BY LEAST(lifted_at, ends_at) LIMIT $1)
                       RETURNING 1),
                     notices AS (
                       DELETE FROM service_notices WHERE id IN (
                         SELECT id FROM service_notices
                         WHERE LEAST(withdrawn_at, ends_at) < now() - interval '1 year'
                         ORDER BY LEAST(withdrawn_at, ends_at) LIMIT $1)
                       RETURNING 1),
                     reports AS (
                       DELETE FROM player_reports WHERE id IN (
                         SELECT id FROM player_reports
                         WHERE created_at < now() - interval '90 days'
                         ORDER BY created_at LIMIT $1)
                       RETURNING 1)
                     SELECT (SELECT count(*) FROM receipts) + (SELECT count(*) FROM sanctions)
                         + (SELECT count(*) FROM notices) + (SELECT count(*) FROM reports),
                       (SELECT count(*) FROM ops_command_receipts
                          WHERE accepted_at < now() - interval '7 days') > $1
                       OR (SELECT count(*) FROM account_sanctions
                          WHERE LEAST(lifted_at, ends_at) < now() - interval '1 year') > $1
                       OR (SELECT count(*) FROM service_notices
                          WHERE LEAST(withdrawn_at, ends_at) < now() - interval '1 year') > $1
                       OR (SELECT count(*) FROM player_reports
                          WHERE created_at < now() - interval '90 days') > $1",
                )
                .bind(BATCH)
                .fetch_one(&self.pool)
                .await
                .map_err(|_| EventStoreError::Unavailable)?;
                let deleted = u16::try_from(deleted).map_err(|_| EventStoreError::Unavailable)?;
                Ok(RetentionBatch { deleted, has_more })
            };
            tokio::time::timeout(allowance, work)
                .await
                .unwrap_or(Err(EventStoreError::Unavailable))
        })
    }
}
