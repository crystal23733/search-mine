use super::{PgStore, audit, db, insert_passkey, lock_membership, sessions, use_passkey};
use crate::{
    domain::{AdminError, AuditAction, AuditDetail, AuditRecord, AuditTarget, FLOW_LIFETIME},
    ports::{
        At, Credential, Enrollment, FlowStage, FlowStart, Hash, NewFlow, NewSession, PasskeyFlow,
        PortFuture, SignInStore,
    },
};
use liar_ops_protocol::Role;
use serde_json::Value;
use sqlx::PgConnection;
use uuid::Uuid;

impl FlowStage {
    const fn as_str(self) -> &'static str {
        match self {
            Self::Register => "passkey_register",
            Self::Assert => "passkey_assert",
        }
    }
}

/// An invitation that can be used now: its ID, role, and the operator it brings back if any.
struct Usable {
    id: Uuid,
    role: Role,
    returning: Option<Uuid>,
}

/// Usable now: unused, unexpired, and issued by someone who may still invite. Codes from the
/// host tool work only while the service has no active owner, and a rejoin invitation only
/// while the operator it names is still disabled.
async fn usable_invitation(
    connection: &mut PgConnection,
    code: Option<Hash>,
    id: Option<Uuid>,
    now: i64,
) -> Result<Usable, AdminError> {
    let row: Option<(Uuid, String, Option<Uuid>)> = sqlx::query_as(
        "SELECT i.id,i.role,i.returning_operator_id FROM ops_admin.operator_invitations i
         WHERE (i.code_hash=$1 OR i.id=$2) AND i.consumed_at IS NULL AND i.expires_at>$3
           AND CASE WHEN i.created_by IS NULL
             THEN NOT EXISTS(SELECT 1 FROM ops_admin.operators WHERE role='owner' AND status='active')
             ELSE EXISTS(SELECT 1 FROM ops_admin.operators WHERE id=i.created_by AND role='owner' AND status='active') END
           AND (i.returning_operator_id IS NULL OR EXISTS(
             SELECT 1 FROM ops_admin.operators WHERE id=i.returning_operator_id AND status='disabled'))",
    )
    .bind(code.as_ref().map(<[u8; 32]>::as_slice))
    .bind(id)
    .bind(now)
    .fetch_optional(connection)
    .await
    .map_err(db)?;
    let (id, role, returning) = row.ok_or(AdminError::InvitationInvalid)?;
    Ok(Usable {
        id,
        role: Role::parse(&role).ok_or(AdminError::Unavailable)?,
        returning,
    })
}

impl SignInStore for PgStore {
    fn start_flow(&self, flow: NewFlow, now: i64) -> PortFuture<'_, ()> {
        Box::pin(async move {
            let mut tx = self.begin().await?;
            // Short-lived rows are cleared as part of normal use instead of by a separate job.
            sqlx::query("DELETE FROM ops_admin.operator_auth_transactions WHERE expires_at<=$1")
                .bind(now)
                .execute(&mut *tx)
                .await
                .map_err(db)?;
            sessions::purge(&mut tx, now).await?;
            let (stage, invitation, operator, state) = match flow.start {
                FlowStart::SignIn(state) => (FlowStage::Assert, None, None, Some(state)),
                FlowStart::Enroll(code) => {
                    let usable = usable_invitation(&mut tx, Some(code), None, now).await?;
                    (FlowStage::Register, Some(usable.id), usable.returning, None)
                }
            };
            sqlx::query("INSERT INTO ops_admin.operator_auth_transactions(id,browser_hash,stage,invitation_id,operator_id,webauthn_state,expires_at) VALUES($1,$2,$3,$4,$5,$6,$7)")
                .bind(flow.id)
                .bind(flow.browser.as_slice())
                .bind(stage.as_str())
                .bind(invitation)
                .bind(operator)
                .bind(state)
                .bind(now + FLOW_LIFETIME)
                .execute(&mut *tx)
                .await
                .map_err(db)?;
            tx.commit().await.map_err(db)
        })
    }

    fn passkey_flow(
        &self,
        browser: Hash,
        stage: FlowStage,
        now: i64,
    ) -> PortFuture<'_, PasskeyFlow> {
        Box::pin(async move {
            let row: Option<(Uuid, Option<Uuid>)> = sqlx::query_as(
                "SELECT id,operator_id FROM ops_admin.operator_auth_transactions WHERE browser_hash=$1 AND stage=$2 AND expires_at>$3",
            )
            .bind(browser.as_slice())
            .bind(stage.as_str())
            .bind(now)
            .fetch_optional(&self.pool)
            .await
            .map_err(db)?;
            let (id, operator) = row.ok_or(AdminError::PasskeyRejected)?;
            Ok(PasskeyFlow { id, operator })
        })
    }

    fn save_flow_state(&self, flow: Uuid, state: Value) -> PortFuture<'_, ()> {
        Box::pin(async move {
            sqlx::query(
                "UPDATE ops_admin.operator_auth_transactions SET webauthn_state=$2 WHERE id=$1",
            )
            .bind(flow)
            .bind(state)
            .execute(&self.pool)
            .await
            .map(|_| ())
            .map_err(db)
        })
    }

    fn take_flow_state(
        &self,
        browser: Hash,
        stage: FlowStage,
        now: i64,
    ) -> PortFuture<'_, (PasskeyFlow, Value)> {
        Box::pin(async move {
            let row: Option<(Uuid, Option<Uuid>, Value)> = sqlx::query_as(
                "WITH taken AS (SELECT id,webauthn_state FROM ops_admin.operator_auth_transactions
                   WHERE browser_hash=$1 AND stage=$2 AND expires_at>$3 AND webauthn_state IS NOT NULL FOR UPDATE)
                 UPDATE ops_admin.operator_auth_transactions t SET webauthn_state=NULL FROM taken
                 WHERE t.id=taken.id RETURNING t.id,t.operator_id,taken.webauthn_state",
            )
            .bind(browser.as_slice())
            .bind(stage.as_str())
            .bind(now)
            .fetch_optional(&self.pool)
            .await
            .map_err(db)?;
            let (id, operator, state) = row.ok_or(AdminError::PasskeyRejected)?;
            Ok((PasskeyFlow { id, operator }, state))
        })
    }

    fn passkey(&self, operator: Uuid, credential: Vec<u8>) -> PortFuture<'_, Option<Value>> {
        Box::pin(async move {
            sqlx::query_scalar(
                "SELECT credential FROM ops_admin.operator_passkeys WHERE operator_id=$1 AND credential_id=$2",
            )
            .bind(operator)
            .bind(credential)
            .fetch_optional(&self.pool)
            .await
            .map_err(db)
        })
    }

    fn sign_in(
        &self,
        flow: Uuid,
        operator: Uuid,
        credential: Credential,
        session: NewSession,
        at: At,
    ) -> PortFuture<'_, ()> {
        Box::pin(async move {
            let mut tx = self.begin().await?;
            let taken = sqlx::query(
                "DELETE FROM ops_admin.operator_auth_transactions WHERE id=$1 AND stage='passkey_assert' AND expires_at>$2",
            )
            .bind(flow)
            .bind(at.now)
            .execute(&mut *tx)
            .await
            .map_err(db)?;
            if taken.rows_affected() != 1 {
                return Err(AdminError::PasskeyRejected);
            }
            // The share lock makes a concurrent disable wait and then revoke this new session.
            let active: Option<Uuid> = sqlx::query_scalar(
                "SELECT id FROM ops_admin.operators WHERE id=$1 AND status='active' FOR SHARE",
            )
            .bind(operator)
            .fetch_optional(&mut *tx)
            .await
            .map_err(db)?;
            active.ok_or(AdminError::PasskeyRejected)?;
            use_passkey(&mut tx, operator, &credential, at.now).await?;
            sessions::insert(&mut tx, operator, &session).await?;
            let record =
                AuditRecord::succeeded(at.request_id, operator, AuditAction::LoginSucceeded)
                    .on(AuditTarget::Session(session.id));
            audit::write(&mut tx, &record, at.now).await?;
            tx.commit().await.map_err(db)
        })
    }

    fn enroll(&self, enrollment: Enrollment, at: At) -> PortFuture<'_, ()> {
        Box::pin(async move {
            let mut tx = self.begin().await?;
            lock_membership(&mut tx).await?;
            let invitation: Option<Option<Uuid>> = sqlx::query_scalar(
                "DELETE FROM ops_admin.operator_auth_transactions WHERE id=$1 AND stage='passkey_register' AND expires_at>$2 RETURNING invitation_id",
            )
            .bind(enrollment.flow)
            .bind(at.now)
            .fetch_optional(&mut *tx)
            .await
            .map_err(db)?;
            let invitation = invitation.ok_or(AdminError::PasskeyRejected)?;
            let usable = usable_invitation(&mut tx, None, invitation, at.now).await?;
            let (operator, action) = match usable.returning {
                None => {
                    let operator = enrollment.flow;
                    sqlx::query("INSERT INTO ops_admin.operators(id,display_name,role,status,created_by,created_at) SELECT $1,$2,role,'active',created_by,$3 FROM ops_admin.operator_invitations WHERE id=$4")
                        .bind(operator)
                        .bind(&enrollment.display_name)
                        .bind(at.now)
                        .bind(usable.id)
                        .execute(&mut *tx)
                        .await
                        .map_err(db)?;
                    (operator, AuditAction::OperatorEnrolled)
                }
                Some(operator) => {
                    rejoin(&mut tx, operator, usable.id, &enrollment.display_name).await?;
                    (operator, AuditAction::OperatorReactivated)
                }
            };
            insert_passkey(
                &mut tx,
                operator,
                &enrollment.passkey_label,
                &enrollment.credential,
                at.now,
            )
            .await?;
            sqlx::query("UPDATE ops_admin.operator_invitations SET consumed_at=$2,consumed_operator_id=$3 WHERE id=$1")
                .bind(usable.id)
                .bind(at.now)
                .bind(operator)
                .execute(&mut *tx)
                .await
                .map_err(db)?;
            sessions::insert(&mut tx, operator, &enrollment.session).await?;
            let record = AuditRecord::succeeded(at.request_id, operator, action)
                .on(AuditTarget::Invitation(usable.id))
                .with(AuditDetail::Role(usable.role));
            audit::write(&mut tx, &record, at.now).await?;
            tx.commit().await.map_err(db)
        })
    }
}

/// Brings a disabled operator back under the invitation's role, with only the passkey being
/// registered now. Someone else's change since the invitation was checked refuses the whole
/// enrollment.
async fn rejoin(
    tx: &mut PgConnection,
    operator: Uuid,
    invitation: Uuid,
    display_name: &str,
) -> Result<(), AdminError> {
    let returned = sqlx::query(
        "UPDATE ops_admin.operators o SET status='active',disabled_at=NULL,role=i.role,display_name=$3,revision=o.revision+1
         FROM ops_admin.operator_invitations i WHERE o.id=$1 AND o.status='disabled' AND i.id=$2",
    )
    .bind(operator)
    .bind(invitation)
    .bind(display_name)
    .execute(&mut *tx)
    .await
    .map_err(db)?;
    if returned.rows_affected() != 1 {
        return Err(AdminError::InvitationInvalid);
    }
    // The lost or replaced authenticator stops working with this enrollment.
    sqlx::query("DELETE FROM ops_admin.operator_passkeys WHERE operator_id=$1")
        .bind(operator)
        .execute(&mut *tx)
        .await
        .map_err(db)?;
    Ok(())
}
