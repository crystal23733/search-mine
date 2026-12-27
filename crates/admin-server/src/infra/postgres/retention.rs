use super::{PgStore, db};
use crate::{
    domain::{AdminError, PURGE_MOST},
    ports::{PortFuture, Purged, RetentionStore},
};

impl RetentionStore for PgStore {
    fn purge_expired(&self, batch: i64) -> PortFuture<'_, Purged> {
        Box::pin(async move {
            if !(1..=PURGE_MOST).contains(&batch) {
                return Err(AdminError::Invalid);
            }
            let limit = i32::try_from(batch).map_err(|_| AdminError::Invalid)?;
            // Only the owner's function may delete audit rows, and it reads the time itself.
            let audit: i32 = sqlx::query_scalar("SELECT ops_admin.purge_expired_audit($1)")
                .bind(limit)
                .fetch_one(&self.pool)
                .await
                .map_err(db)?;
            // The operator row stays so that the audit keeps naming who acted.
            let passkeys = sqlx::query(
                "DELETE FROM ops_admin.operator_passkeys WHERE id IN (
                   SELECT p.id FROM ops_admin.operator_passkeys p
                   JOIN ops_admin.operators o ON o.id = p.operator_id
                   WHERE o.status = 'disabled'
                     AND o.disabled_at < extract(epoch FROM now() - interval '1 year')
                   ORDER BY o.disabled_at, p.id LIMIT $1)",
            )
            .bind(batch)
            .execute(&self.pool)
            .await
            .map_err(db)?
            .rows_affected();
            Ok(Purged {
                audit: u64::try_from(audit).map_err(|_| AdminError::Unavailable)?,
                passkeys,
            })
        })
    }
}
