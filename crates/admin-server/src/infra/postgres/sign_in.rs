use super::{PgStore, audit, db, insert_passkey, lock_membership, sessions, unique, use_passkey};
use crate::{
    domain::{
        AdminError, AuditAction, AuditDetail, AuditRecord, AuditTarget, FLOW_LIFETIME,
        SubjectDigest,
    },
    ports::{
        Admission, At, ClaimedFlow, Credential, Enrollment, FlowStage, Hash, NewFlow, NewSession,
        PasskeyFlow, PortFuture, SignInStore,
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

/// Usable now: unused, unexpired, and issued by someone who may still invite. Codes from the
/// host tool work only while the service has no active owner.
async fn usable_invitation(
    connection: &mut PgConnection,
    code: Option<Hash>,
    id: Option<Uuid>,
    now: i64,
) -> Result<(Uuid, Role), AdminError> {
    let row: Option<(Uuid, String)> = sqlx::query_as(
        "SELECT i.id,i.role FROM ops_admin.operator_invitations i
         WHERE (i.code_hash=$1 OR i.id=$2) AND i.consumed_at IS NULL AND i.expires_at>$3
           AND CASE WHEN i.created_by IS NULL
             THEN NOT EXISTS(SELECT 1 FROM ops_admin.operators WHERE role='owner' AND status='active')
             ELSE EXISTS(SELECT 1 FROM ops_admin.operators WHERE id=i.created_by AND role='owner' AND status='active') END",
    )
    .bind(code.as_ref().map(<[u8; 32]>::as_slice))
    .bind(id)
    .bind(now)
    .fetch_optional(connection)
    .await
    .map_err(db)?;
    let (id, role) = row.ok_or(AdminError::InvitationInvalid)?;
    Ok((id, Role::parse(&role).ok_or(AdminError::Unavailable)?))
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
            let invitation = match flow.invitation {
                Some(code) => Some(usable_invitation(&mut tx, Some(code), None, now).await?.0),
                None => None,
            };
            sqlx::query("INSERT INTO ops_admin.operator_auth_transactions(id,browser_hash,state_hash,stage,invitation_id,expires_at) VALUES($1,$2,$3,'oauth',$4,$5)")
                .bind(flow.id)
                .bind(flow.browser.as_slice())
                .bind(flow.state.as_slice())
                .bind(invitation)
                .bind(now + FLOW_LIFETIME)
                .execute(&mut *tx)
                .await
                .map_err(db)?;
            tx.commit().await.map_err(db)
        })
    }

    fn claim_flow(
        &self,
        browser: Hash,
        state: Hash,
        now: i64,
    ) -> PortFuture<'_, Option<ClaimedFlow>> {
        Box::pin(async move {
            let row: Option<(Uuid, Option<Uuid>)> = sqlx::query_as(
                "UPDATE ops_admin.operator_auth_transactions SET stage='verifying',state_hash=NULL WHERE browser_hash=$1 AND state_hash=$2 AND stage='oauth' AND expires_at>$3 RETURNING id,invitation_id",
            )
            .bind(browser.as_slice())
            .bind(state.as_slice())
            .bind(now)
            .fetch_optional(&self.pool)
            .await
            .map_err(db)?;
            Ok(row.map(|(id, invitation)| ClaimedFlow { id, invitation }))
        })
    }

    fn admit(
        &self,
        flow: ClaimedFlow,
        digests: Vec<SubjectDigest>,
        at: At,
    ) -> PortFuture<'_, Admission> {
        Box::pin(async move {
            let mut tx = self.begin().await?;
            let versions: Vec<i32> = digests.iter().map(|digest| digest.version).collect();
            let values: Vec<Vec<u8>> = digests.iter().map(|digest| digest.value.to_vec()).collect();
            let known: Option<(Uuid, bool)> = sqlx::query_as(
                "SELECT o.id,o.status='active' FROM ops_admin.operator_identities i JOIN ops_admin.operators o ON o.id=i.operator_id
                 JOIN unnest($1::int[],$2::bytea[]) AS d(version,value) ON d.version=i.digest_key_version AND d.value=i.subject_digest
                 WHERE i.provider='google'",
            )
            .bind(&versions)
            .bind(&values)
            .fetch_optional(&mut *tx)
            .await
            .map_err(db)?;
            let (stage, operator, admission) = match (flow.invitation, known) {
                (None, Some((operator, true))) => {
                    (FlowStage::Assert, Some(operator), Admission::Assert)
                }
                (Some(_), None) => (FlowStage::Register, None, Admission::Register),
                // A disabled operator comes back through a new invitation, with a new passkey.
                (Some(_), Some((operator, false))) => {
                    (FlowStage::Register, Some(operator), Admission::Register)
                }
                (invitation, known) => {
                    let reason = if invitation.is_some() {
                        "already_registered"
                    } else {
                        "not_allowed"
                    };
                    let operator = known.map(|(id, _)| id);
                    sqlx::query("DELETE FROM ops_admin.operator_auth_transactions WHERE id=$1")
                        .bind(flow.id)
                        .execute(&mut *tx)
                        .await
                        .map_err(db)?;
                    let record = AuditRecord::denied(
                        at.request_id,
                        operator,
                        AuditAction::LoginDenied,
                        reason,
                    );
                    audit::write(&mut tx, &record, at.now).await?;
                    tx.commit().await.map_err(db)?;
                    return Ok(Admission::Refused);
                }
            };
            let current = digests.first().ok_or(AdminError::Unavailable)?;
            let moved = sqlx::query("UPDATE ops_admin.operator_auth_transactions SET stage=$2,operator_id=$3,subject_digest=$4,digest_key_version=$5,expires_at=$6 WHERE id=$1 AND stage='verifying'")
                .bind(flow.id)
                .bind(stage.as_str())
                .bind(operator)
                .bind(current.value.as_slice())
                .bind(current.version)
                .bind(at.now + FLOW_LIFETIME)
                .execute(&mut *tx)
                .await
                .map_err(db)?;
            if moved.rows_affected() != 1 {
                return Ok(Admission::Refused);
            }
            tx.commit().await.map_err(db)?;
            Ok(admission)
        })
    }

    fn abandon_flow(&self, flow: Uuid) -> PortFuture<'_, ()> {
        Box::pin(async move {
            sqlx::query("DELETE FROM ops_admin.operator_auth_transactions WHERE id=$1")
                .bind(flow)
                .execute(&self.pool)
                .await
                .map(|_| ())
                .map_err(db)
        })
    }

    fn passkey_flow(
        &self,
        browser: Hash,
        stage: FlowStage,
        now: i64,
    ) -> PortFuture<'_, PasskeyFlow> {
        Box::pin(async move {
            let row: Option<(Uuid, Option<Uuid>, Vec<Value>)> = sqlx::query_as(
                "SELECT t.id,t.operator_id,ARRAY(SELECT p.credential FROM ops_admin.operator_passkeys p WHERE p.operator_id=t.operator_id ORDER BY p.id)
                 FROM ops_admin.operator_auth_transactions t WHERE t.browser_hash=$1 AND t.stage=$2 AND t.expires_at>$3",
            )
            .bind(browser.as_slice())
            .bind(stage.as_str())
            .bind(now)
            .fetch_optional(&self.pool)
            .await
            .map_err(db)?;
            let (id, operator, credentials) = row.ok_or(AdminError::PasskeyRejected)?;
            Ok(PasskeyFlow {
                id,
                operator,
                credentials,
            })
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
            Ok((
                PasskeyFlow {
                    id,
                    operator,
                    credentials: Vec::new(),
                },
                state,
            ))
        })
    }

    fn sign_in(
        &self,
        flow: Uuid,
        credential: Credential,
        session: NewSession,
        at: At,
    ) -> PortFuture<'_, ()> {
        Box::pin(async move {
            let mut tx = self.begin().await?;
            let row: Option<(Uuid, Vec<u8>, i32)> = sqlx::query_as(
                "DELETE FROM ops_admin.operator_auth_transactions WHERE id=$1 AND stage='passkey_assert' AND expires_at>$2 RETURNING operator_id,subject_digest,digest_key_version",
            )
            .bind(flow)
            .bind(at.now)
            .fetch_optional(&mut *tx)
            .await
            .map_err(db)?;
            let (operator, digest, version) = row.ok_or(AdminError::PasskeyRejected)?;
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
            // Moves the identity to the current digest key while keys rotate.
            sqlx::query("UPDATE ops_admin.operator_identities SET subject_digest=$2,digest_key_version=$3 WHERE operator_id=$1 AND digest_key_version<>$3")
                .bind(operator)
                .bind(digest)
                .bind(version)
                .execute(&mut *tx)
                .await
                .map_err(db)?;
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
            let row: Option<RegisterFlow> = sqlx::query_as(
                "DELETE FROM ops_admin.operator_auth_transactions WHERE id=$1 AND stage='passkey_register' AND expires_at>$2 RETURNING invitation_id,operator_id,subject_digest,digest_key_version",
            )
            .bind(enrollment.flow)
            .bind(at.now)
            .fetch_optional(&mut *tx)
            .await
            .map_err(db)?;
            let (invitation, returning, digest, version) =
                row.ok_or(AdminError::PasskeyRejected)?;
            let (invitation, role) = usable_invitation(&mut tx, None, invitation, at.now).await?;
            let (operator, action) = match returning {
                None => {
                    let operator = enrollment.flow;
                    sqlx::query("INSERT INTO ops_admin.operators(id,display_name,role,status,created_by,created_at) SELECT $1,$2,role,'active',created_by,$3 FROM ops_admin.operator_invitations WHERE id=$4")
                        .bind(operator)
                        .bind(&enrollment.display_name)
                        .bind(at.now)
                        .bind(invitation)
                        .execute(&mut *tx)
                        .await
                        .map_err(db)?;
                    sqlx::query("INSERT INTO ops_admin.operator_identities(id,operator_id,provider,subject_digest,digest_key_version,linked_at) VALUES($1,$2,'google',$3,$4,$5)")
                        .bind(Uuid::new_v4())
                        .bind(operator)
                        .bind(digest)
                        .bind(version)
                        .bind(at.now)
                        .execute(&mut *tx)
                        .await
                        .map_err(unique)?;
                    (operator, AuditAction::OperatorEnrolled)
                }
                Some(operator) => {
                    rejoin(
                        &mut tx,
                        operator,
                        invitation,
                        &enrollment.display_name,
                        &digest,
                        version,
                    )
                    .await?;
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
                .bind(invitation)
                .bind(at.now)
                .bind(operator)
                .execute(&mut *tx)
                .await
                .map_err(db)?;
            sessions::insert(&mut tx, operator, &enrollment.session).await?;
            let record = AuditRecord::succeeded(at.request_id, operator, action)
                .on(AuditTarget::Invitation(invitation))
                .with(AuditDetail::Role(role));
            audit::write(&mut tx, &record, at.now).await?;
            tx.commit().await.map_err(db)
        })
    }
}

/// A taken registration: its invitation, the operator it brings back if any, and the digest.
type RegisterFlow = (Option<Uuid>, Option<Uuid>, Vec<u8>, i32);

/// Brings a disabled operator back under the invitation's role, with only the passkey being
/// registered now. Someone else's change since the Google step refuses the whole enrollment.
async fn rejoin(
    tx: &mut PgConnection,
    operator: Uuid,
    invitation: Uuid,
    display_name: &str,
    digest: &[u8],
    version: i32,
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
    sqlx::query("UPDATE ops_admin.operator_identities SET subject_digest=$2,digest_key_version=$3 WHERE operator_id=$1 AND digest_key_version<>$3")
        .bind(operator)
        .bind(digest)
        .bind(version)
        .execute(&mut *tx)
        .await
        .map_err(db)?;
    Ok(())
}
