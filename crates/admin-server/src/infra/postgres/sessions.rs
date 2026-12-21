use super::{PgStore, audit, db, insert_passkey, use_passkey};
use crate::{
    domain::{
        AdminError, AuditAction, AuditRecord, AuditTarget, FLOW_LIFETIME, MAX_PASSKEYS,
        SessionTimes,
    },
    ports::{
        At, Ceremony, Credential, CurrentSession, Hash, NewSession, PasskeyStore, PortFuture,
        SessionStore,
    },
};
use liar_admin_protocol::{OwnSessionView, PasskeyView};
use liar_ops_protocol::Role;
use serde_json::Value;
use sqlx::{PgConnection, Row};
use uuid::Uuid;

const KEEP_ENDED_SESSIONS: i64 = 7 * 24 * 60 * 60;

impl Ceremony {
    const fn as_str(self) -> &'static str {
        match self {
            Self::Reauth => "reauth",
            Self::PasskeyAdd => "passkey_add",
        }
    }
}

pub(super) async fn insert(
    connection: &mut PgConnection,
    operator: Uuid,
    session: &NewSession,
) -> Result<(), AdminError> {
    sqlx::query("INSERT INTO ops_admin.operator_sessions(id,operator_id,token_hash,created_at,last_seen_at,idle_expires_at,absolute_expires_at) VALUES($1,$2,$3,$4,$4,$5,$6)")
        .bind(session.id)
        .bind(operator)
        .bind(session.token.as_slice())
        .bind(session.times.created_at)
        .bind(session.times.idle_expires_at)
        .bind(session.times.absolute_expires_at)
        .execute(connection)
        .await
        .map(|_| ())
        .map_err(db)
}

pub(super) async fn purge(connection: &mut PgConnection, now: i64) -> Result<(), AdminError> {
    sqlx::query("DELETE FROM ops_admin.operator_sessions WHERE LEAST(idle_expires_at,COALESCE(revoked_at,idle_expires_at))<=$1")
        .bind(now - KEEP_ENDED_SESSIONS)
        .execute(connection)
        .await
        .map(|_| ())
        .map_err(db)
}

/// Used when an operator loses access or changes role.
pub(super) async fn revoke_all(
    connection: &mut PgConnection,
    operator: Uuid,
    now: i64,
) -> Result<(), AdminError> {
    sqlx::query("UPDATE ops_admin.operator_sessions SET revoked_at=$2 WHERE operator_id=$1 AND revoked_at IS NULL")
        .bind(operator)
        .bind(now)
        .execute(connection)
        .await
        .map(|_| ())
        .map_err(db)
}

impl SessionStore for PgStore {
    fn resolve(
        &self,
        token: Hash,
        now: i64,
        extend: bool,
    ) -> PortFuture<'_, Option<CurrentSession>> {
        Box::pin(async move {
            let row = sqlx::query(
                "SELECT s.id,s.operator_id,s.created_at,s.idle_expires_at,s.absolute_expires_at,s.last_reauth_at,o.display_name,o.role
                 FROM ops_admin.operator_sessions s JOIN ops_admin.operators o ON o.id=s.operator_id
                 WHERE s.token_hash=$1 AND s.revoked_at IS NULL AND o.status='active'",
            )
            .bind(token.as_slice())
            .fetch_optional(&self.pool)
            .await
            .map_err(db)?;
            let Some(row) = row else { return Ok(None) };
            let role: String = row.try_get("role").map_err(db)?;
            let mut session = CurrentSession {
                id: row.try_get("id").map_err(db)?,
                operator_id: row.try_get("operator_id").map_err(db)?,
                display_name: row.try_get("display_name").map_err(db)?,
                role: Role::parse(&role).ok_or(AdminError::Unavailable)?,
                times: SessionTimes {
                    created_at: row.try_get("created_at").map_err(db)?,
                    idle_expires_at: row.try_get("idle_expires_at").map_err(db)?,
                    absolute_expires_at: row.try_get("absolute_expires_at").map_err(db)?,
                },
                last_reauth_at: row.try_get("last_reauth_at").map_err(db)?,
            };
            if !session.times.live(now) {
                return Ok(None);
            }
            if extend {
                session.times = session.times.touch(now);
                sqlx::query("UPDATE ops_admin.operator_sessions SET last_seen_at=GREATEST(last_seen_at,$2),idle_expires_at=GREATEST(idle_expires_at,$3) WHERE id=$1")
                    .bind(session.id)
                    .bind(now)
                    .bind(session.times.idle_expires_at)
                    .execute(&self.pool)
                    .await
                    .map_err(db)?;
            }
            Ok(Some(session))
        })
    }

    fn sessions(&self, session: &CurrentSession, now: i64) -> PortFuture<'_, Vec<OwnSessionView>> {
        let (operator, current) = (session.operator_id, session.id);
        Box::pin(async move {
            let rows: Vec<(Uuid, i64, i64, i64)> = sqlx::query_as(
                "SELECT id,created_at,last_seen_at,absolute_expires_at FROM ops_admin.operator_sessions
                 WHERE operator_id=$1 AND revoked_at IS NULL AND idle_expires_at>$2 AND absolute_expires_at>$2 ORDER BY last_seen_at DESC,id",
            )
            .bind(operator)
            .bind(now)
            .fetch_all(&self.pool)
            .await
            .map_err(db)?;
            Ok(rows
                .into_iter()
                .map(
                    |(id, created_at, last_seen_at, absolute_expires_at)| OwnSessionView {
                        id,
                        current: id == current,
                        created_at,
                        last_seen_at,
                        absolute_expires_at,
                    },
                )
                .collect())
        })
    }

    fn revoke(&self, session: &CurrentSession, target: Uuid, at: At) -> PortFuture<'_, ()> {
        let (operator, current) = (session.operator_id, session.id);
        Box::pin(async move {
            let mut tx = self.begin().await?;
            let revoked = sqlx::query("UPDATE ops_admin.operator_sessions SET revoked_at=$3 WHERE id=$1 AND operator_id=$2 AND revoked_at IS NULL")
                .bind(target)
                .bind(operator)
                .bind(at.now)
                .execute(&mut *tx)
                .await
                .map_err(db)?;
            if revoked.rows_affected() != 1 {
                return Err(AdminError::NotFound);
            }
            let action = if target == current {
                AuditAction::LoggedOut
            } else {
                AuditAction::SessionRevoked
            };
            let record = AuditRecord::succeeded(at.request_id, operator, action)
                .on(AuditTarget::Session(target));
            audit::write(&mut tx, &record, at.now).await?;
            tx.commit().await.map_err(db)
        })
    }

    fn begin_ceremony(
        &self,
        session: Uuid,
        kind: Ceremony,
        state: Value,
        now: i64,
    ) -> PortFuture<'_, ()> {
        Box::pin(async move {
            sqlx::query("UPDATE ops_admin.operator_sessions SET ceremony_kind=$2,ceremony_state=$3,ceremony_expires_at=$4 WHERE id=$1")
                .bind(session)
                .bind(kind.as_str())
                .bind(state)
                .bind(now + FLOW_LIFETIME)
                .execute(&self.pool)
                .await
                .map(|_| ())
                .map_err(db)
        })
    }

    fn take_ceremony(&self, session: Uuid, kind: Ceremony, now: i64) -> PortFuture<'_, Value> {
        Box::pin(async move {
            let state: Option<Value> = sqlx::query_scalar(
                "WITH taken AS (SELECT id,ceremony_state FROM ops_admin.operator_sessions WHERE id=$1 AND ceremony_kind=$2 AND ceremony_expires_at>$3 FOR UPDATE)
                 UPDATE ops_admin.operator_sessions s SET ceremony_kind=NULL,ceremony_state=NULL,ceremony_expires_at=NULL FROM taken
                 WHERE s.id=taken.id RETURNING taken.ceremony_state",
            )
            .bind(session)
            .bind(kind.as_str())
            .bind(now)
            .fetch_optional(&self.pool)
            .await
            .map_err(db)?;
            state.ok_or(AdminError::PasskeyRejected)
        })
    }

    fn reauthenticate(
        &self,
        session: &CurrentSession,
        credential: Credential,
        at: At,
    ) -> PortFuture<'_, ()> {
        let (operator, id) = (session.operator_id, session.id);
        Box::pin(async move {
            let mut tx = self.begin().await?;
            use_passkey(&mut tx, operator, &credential, at.now).await?;
            sqlx::query("UPDATE ops_admin.operator_sessions SET last_reauth_at=$2 WHERE id=$1")
                .bind(id)
                .bind(at.now)
                .execute(&mut *tx)
                .await
                .map_err(db)?;
            let record =
                AuditRecord::succeeded(at.request_id, operator, AuditAction::ReauthSucceeded);
            audit::write(&mut tx, &record, at.now).await?;
            tx.commit().await.map_err(db)
        })
    }
}

impl PasskeyStore for PgStore {
    fn passkeys(&self, operator: Uuid) -> PortFuture<'_, Vec<PasskeyView>> {
        Box::pin(async move {
            let rows: Vec<(Uuid, String, i64, Option<i64>)> = sqlx::query_as(
                "SELECT id,label,created_at,last_used_at FROM ops_admin.operator_passkeys WHERE operator_id=$1 ORDER BY created_at,id",
            )
            .bind(operator)
            .fetch_all(&self.pool)
            .await
            .map_err(db)?;
            Ok(rows
                .into_iter()
                .map(|(id, label, created_at, last_used_at)| PasskeyView {
                    id,
                    label,
                    created_at,
                    last_used_at,
                })
                .collect())
        })
    }

    fn credentials(&self, operator: Uuid) -> PortFuture<'_, Vec<Value>> {
        Box::pin(async move {
            sqlx::query_scalar("SELECT credential FROM ops_admin.operator_passkeys WHERE operator_id=$1 ORDER BY id")
                .bind(operator)
                .fetch_all(&self.pool)
                .await
                .map_err(db)
        })
    }

    fn add_passkey(
        &self,
        operator: Uuid,
        label: String,
        credential: Credential,
        at: At,
    ) -> PortFuture<'_, ()> {
        Box::pin(async move {
            let mut tx = self.begin().await?;
            if locked_count(&mut tx, operator).await? >= MAX_PASSKEYS {
                return Err(AdminError::LimitReached);
            }
            let id = insert_passkey(&mut tx, operator, &label, &credential, at.now).await?;
            let record = AuditRecord::succeeded(at.request_id, operator, AuditAction::PasskeyAdded)
                .on(AuditTarget::Passkey(id));
            audit::write(&mut tx, &record, at.now).await?;
            tx.commit().await.map_err(db)
        })
    }

    fn remove_passkey(&self, operator: Uuid, passkey: Uuid, at: At) -> PortFuture<'_, ()> {
        Box::pin(async move {
            let mut tx = self.begin().await?;
            let count = locked_count(&mut tx, operator).await?;
            let removed = sqlx::query(
                "DELETE FROM ops_admin.operator_passkeys WHERE id=$1 AND operator_id=$2",
            )
            .bind(passkey)
            .bind(operator)
            .execute(&mut *tx)
            .await
            .map_err(db)?;
            if removed.rows_affected() != 1 {
                return Err(AdminError::NotFound);
            }
            if count < 2 {
                return Err(AdminError::Conflict);
            }
            let record =
                AuditRecord::succeeded(at.request_id, operator, AuditAction::PasskeyRemoved)
                    .on(AuditTarget::Passkey(passkey));
            audit::write(&mut tx, &record, at.now).await?;
            tx.commit().await.map_err(db)
        })
    }
}

/// Holds the operator row so concurrent requests cannot pass the same count.
async fn locked_count(connection: &mut PgConnection, operator: Uuid) -> Result<i64, AdminError> {
    sqlx::query("SELECT 1 FROM ops_admin.operators WHERE id=$1 FOR UPDATE")
        .bind(operator)
        .execute(&mut *connection)
        .await
        .map_err(db)?;
    sqlx::query_scalar("SELECT count(*) FROM ops_admin.operator_passkeys WHERE operator_id=$1")
        .bind(operator)
        .fetch_one(connection)
        .await
        .map_err(db)
}
