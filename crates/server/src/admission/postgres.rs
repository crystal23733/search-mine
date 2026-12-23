use super::{Notice, ServiceSnapshot, ServiceSource, SourceFuture, SourceUnavailable, Window};
use liar_ops_protocol::service::{NoticeText, SwitchKey};
use liar_protocol::notices::ServiceNoticeKind;
use sqlx::PgPool;
use std::{collections::HashMap, time::Duration};
use uuid::Uuid;

const READ_LIMIT: Duration = Duration::from_secs(2);

/// Reads what is still to come: notices not withdrawn or ended, windows not cancelled or ended,
/// and the seven switches. Times are floored to seconds, so an early end opens at once.
pub struct PgServiceSource {
    pool: PgPool,
}
impl PgServiceSource {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    async fn read(&self) -> Result<ServiceSnapshot, sqlx::Error> {
        let mut tx = self.pool.begin().await?;
        // One snapshot of all three, so a command cannot land between the reads.
        sqlx::query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ READ ONLY")
            .execute(&mut *tx)
            .await?;
        let notices: Vec<(Uuid, String, i64, i64)> = sqlx::query_as(
            "SELECT id, kind, floor(EXTRACT(EPOCH FROM starts_at))::bigint,
                    floor(EXTRACT(EPOCH FROM ends_at))::bigint
             FROM service_notices WHERE withdrawn_at IS NULL AND ends_at > now()",
        )
        .fetch_all(&mut *tx)
        .await?;
        let ids: Vec<Uuid> = notices.iter().map(|notice| notice.0).collect();
        let texts: Vec<(Uuid, String, String, String)> = sqlx::query_as(
            "SELECT notice_id, locale, title, body FROM service_notice_texts
             WHERE notice_id = ANY($1) ORDER BY notice_id, locale",
        )
        .bind(&ids)
        .fetch_all(&mut *tx)
        .await?;
        let windows: Vec<(Uuid, i64, i64)> = sqlx::query_as(
            "SELECT id, floor(EXTRACT(EPOCH FROM starts_at))::bigint,
                    floor(EXTRACT(EPOCH FROM ends_at))::bigint
             FROM maintenance_windows WHERE cancelled_at IS NULL AND ends_at > now()",
        )
        .fetch_all(&mut *tx)
        .await?;
        let switches: Vec<(String, bool)> =
            sqlx::query_as("SELECT key, enabled FROM service_switches")
                .fetch_all(&mut *tx)
                .await?;
        tx.commit().await?;

        let mut by_notice: HashMap<Uuid, Vec<NoticeText>> = HashMap::new();
        for (notice, locale, title, body) in texts {
            by_notice.entry(notice).or_default().push(NoticeText {
                locale,
                title,
                body,
            });
        }
        let corrupt = || sqlx::Error::Protocol("unexpected service state".into());
        let notices = notices
            .into_iter()
            .map(|(id, kind, starts_at, ends_at)| {
                let kind = match kind.as_str() {
                    "info" => ServiceNoticeKind::Info,
                    "incident" => ServiceNoticeKind::Incident,
                    "maintenance" => ServiceNoticeKind::Maintenance,
                    _ => return Err(corrupt()),
                };
                Ok(Notice {
                    id,
                    kind,
                    starts_at,
                    ends_at,
                    texts: by_notice.remove(&id).unwrap_or_default(),
                })
            })
            .collect::<Result<_, _>>()?;
        let windows = windows
            .into_iter()
            .map(|(id, starts_at, ends_at)| Window {
                id,
                starts_at,
                ends_at,
            })
            .collect();
        let mut snapshot = ServiceSnapshot {
            notices,
            windows,
            switches: HashMap::new(),
        };
        for (key, enabled) in switches {
            snapshot
                .switches
                .insert(SwitchKey::parse(&key).ok_or_else(corrupt)?, enabled);
        }
        // Every switch is a row from the migration on; a missing one is not read as on.
        if snapshot.switches.len() != SwitchKey::ALL.len() {
            return Err(corrupt());
        }
        Ok(snapshot)
    }
}
impl ServiceSource for PgServiceSource {
    fn load(&self) -> SourceFuture<'_> {
        Box::pin(async move {
            match tokio::time::timeout(READ_LIMIT, self.read()).await {
                Ok(Ok(snapshot)) => Ok(snapshot),
                _ => Err(SourceUnavailable),
            }
        })
    }
}
