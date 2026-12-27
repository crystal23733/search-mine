//! Every change and its audit row share one transaction: if the audit cannot be written,
//! the change does not happen.
mod audit;
mod operators;
mod reads;
mod retention;
mod sessions;
mod sign_in;
pub use reads::*;

use crate::{
    domain::AdminError,
    ports::{Credential, PortFuture, Readiness},
};
use sqlx::{
    PgConnection, PgPool, Postgres, Transaction,
    postgres::{PgConnectOptions, PgPoolOptions},
};
use std::{str::FromStr, time::Duration};
use uuid::Uuid;

/// The operators' own data.
pub fn connect(url: &str) -> Result<PgPool, AdminError> {
    pool(
        url,
        4,
        &[("statement_timeout", "5s"), ("lock_timeout", "3s")],
    )
}

/// Game data. Few connections and a short limit, so looking never competes with playing.
pub fn connect_reads(url: &str) -> Result<PgPool, AdminError> {
    let options = [
        ("default_transaction_read_only", "on"),
        ("statement_timeout", "2s"),
        ("lock_timeout", "1s"),
    ];
    pool(url, 3, &options)
}

/// Connects on first use, so a database restart does not stop the service from starting.
fn pool(url: &str, connections: u32, options: &[(&str, &str)]) -> Result<PgPool, AdminError> {
    let options = PgConnectOptions::from_str(url)
        .map_err(|_| AdminError::Invalid)?
        .application_name("liar-admin")
        .options(options.iter().copied());
    Ok(PgPoolOptions::new()
        .max_connections(connections)
        .acquire_timeout(Duration::from_secs(3))
        .connect_lazy_with(options))
}

pub struct PgStore {
    pool: PgPool,
}
impl PgStore {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
    pub async fn close(&self) {
        self.pool.close().await;
    }
    async fn begin(&self) -> Result<Transaction<'static, Postgres>, AdminError> {
        self.pool.begin().await.map_err(db)
    }
}

impl Readiness for PgStore {
    fn ready(&self) -> PortFuture<'_, ()> {
        Box::pin(async move {
            sqlx::query("SELECT 1 FROM ops_admin.operators LIMIT 1")
                .execute(&self.pool)
                .await
                .map(|_| ())
                .map_err(db)
        })
    }
}

/// Only the SQLSTATE is logged: messages may quote values.
fn db(error: sqlx::Error) -> AdminError {
    let state = error
        .as_database_error()
        .and_then(|error| error.code())
        .map_or_else(|| "connection".into(), |code| code.into_owned());
    eprintln!("operator storage failed: {state}");
    AdminError::Unavailable
}

/// A unique key that already exists is the caller's conflict rather than an outage.
fn unique(error: sqlx::Error) -> AdminError {
    if error
        .as_database_error()
        .is_some_and(|error| error.is_unique_violation())
    {
        return AdminError::Conflict;
    }
    db(error)
}

/// Serializes changes to who may operate the service, so owner counts cannot race.
async fn lock_membership(connection: &mut PgConnection) -> Result<(), AdminError> {
    sqlx::query("SELECT pg_advisory_xact_lock(hashtext('ops_admin.operators'))")
        .execute(connection)
        .await
        .map(|_| ())
        .map_err(db)
}

/// Records the verified use. No row means the passkey was removed in the meantime.
async fn use_passkey(
    connection: &mut PgConnection,
    operator: Uuid,
    credential: &Credential,
    now: i64,
) -> Result<(), AdminError> {
    let used = sqlx::query(
        "UPDATE ops_admin.operator_passkeys SET credential=$3,last_used_at=$4 WHERE operator_id=$1 AND credential_id=$2",
    )
    .bind(operator)
    .bind(&credential.id)
    .bind(&credential.record)
    .bind(now)
    .execute(connection)
    .await
    .map_err(db)?;
    if used.rows_affected() != 1 {
        return Err(AdminError::PasskeyRejected);
    }
    Ok(())
}

async fn insert_passkey(
    connection: &mut PgConnection,
    operator: Uuid,
    label: &str,
    credential: &Credential,
    now: i64,
) -> Result<Uuid, AdminError> {
    let id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO ops_admin.operator_passkeys(id,operator_id,credential_id,credential,label,created_at) VALUES($1,$2,$3,$4,$5,$6)",
    )
    .bind(id)
    .bind(operator)
    .bind(&credential.id)
    .bind(&credential.record)
    .bind(label)
    .bind(now)
    .execute(connection)
    .await
    .map_err(unique)?;
    Ok(id)
}
