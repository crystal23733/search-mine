use super::{PgStore, audit, db, lock_membership, sessions};
use crate::{
    domain::{
        AdminError, AuditAction, AuditDetail, AuditRecord, AuditTarget, BOOTSTRAP_LIFETIME,
        INVITATION_LIFETIME, Operator, check_disable, check_role_change,
    },
    ports::{At, Hash, OperatorStore, PortFuture},
};
use liar_admin_protocol::{OperatorStatus, OperatorView};
use liar_ops_protocol::{Permission, Role};
use sqlx::{PgConnection, Row};
use uuid::Uuid;

/// Reads the facts a membership rule needs; the caller holds the membership lock.
async fn facts(
    connection: &mut PgConnection,
    actor: Uuid,
    target: Uuid,
) -> Result<(Operator, Operator, usize), AdminError> {
    let rows: Vec<(Uuid, String, bool, i64)> = sqlx::query_as(
        "SELECT id,role,status='active',revision FROM ops_admin.operators WHERE id IN ($1,$2) OR (role='owner' AND status='active')",
    )
    .bind(actor)
    .bind(target)
    .fetch_all(connection)
    .await
    .map_err(db)?;
    let operators = rows
        .into_iter()
        .map(|(id, role, active, revision)| {
            let role = Role::parse(&role).ok_or(AdminError::Unavailable)?;
            Ok(Operator {
                id,
                role,
                active,
                revision,
            })
        })
        .collect::<Result<Vec<_>, AdminError>>()?;
    let find = |id| operators.iter().find(|operator| operator.id == id).cloned();
    let owners = operators
        .iter()
        .filter(|o| o.active && o.role == Role::Owner)
        .count();
    Ok((
        find(actor).ok_or(AdminError::Forbidden)?,
        find(target).ok_or(AdminError::NotFound)?,
        owners,
    ))
}

async fn insert_invitation(
    connection: &mut PgConnection,
    code: Hash,
    role: Role,
    created_by: Option<Uuid>,
    returning: Option<Uuid>,
    now: i64,
    expires_at: i64,
) -> Result<Uuid, AdminError> {
    let id = Uuid::new_v4();
    sqlx::query("INSERT INTO ops_admin.operator_invitations(id,code_hash,role,created_by,returning_operator_id,created_at,expires_at) VALUES($1,$2,$3,$4,$5,$6,$7)")
        .bind(id)
        .bind(code.as_slice())
        .bind(role.as_str())
        .bind(created_by)
        .bind(returning)
        .bind(now)
        .bind(expires_at)
        .execute(connection)
        .await
        .map_err(db)?;
    Ok(id)
}

impl OperatorStore for PgStore {
    fn operators(&self) -> PortFuture<'_, Vec<OperatorView>> {
        Box::pin(async move {
            let rows = sqlx::query("SELECT id,display_name,role,status,created_at,disabled_at,revision FROM ops_admin.operators ORDER BY status,created_at,id")
                .fetch_all(&self.pool)
                .await
                .map_err(db)?;
            rows.iter()
                .map(|row| {
                    let role: String = row.try_get("role").map_err(db)?;
                    let status: String = row.try_get("status").map_err(db)?;
                    Ok(OperatorView {
                        id: row.try_get("id").map_err(db)?,
                        display_name: row.try_get("display_name").map_err(db)?,
                        role: Role::parse(&role).ok_or(AdminError::Unavailable)?,
                        status: if status == "active" {
                            OperatorStatus::Active
                        } else {
                            OperatorStatus::Disabled
                        },
                        created_at: row.try_get("created_at").map_err(db)?,
                        disabled_at: row.try_get("disabled_at").map_err(db)?,
                        revision: row.try_get("revision").map_err(db)?,
                    })
                })
                .collect()
        })
    }

    fn invite(
        &self,
        actor: Uuid,
        code: Hash,
        role: Role,
        returning: Option<Uuid>,
        at: At,
    ) -> PortFuture<'_, i64> {
        Box::pin(async move {
            let mut tx = self.begin().await?;
            lock_membership(&mut tx).await?;
            let (actor_now, _, _) = facts(&mut tx, actor, actor).await?;
            if !actor_now.active || !actor_now.role.allows(Permission::ManageOperators) {
                return Err(AdminError::Forbidden);
            }
            if let Some(operator) = returning {
                let disabled: Option<bool> = sqlx::query_scalar(
                    "SELECT status='disabled' FROM ops_admin.operators WHERE id=$1",
                )
                .bind(operator)
                .fetch_optional(&mut *tx)
                .await
                .map_err(db)?;
                if disabled != Some(true) {
                    return Err(AdminError::Conflict);
                }
            }
            let expires_at = at.now + INVITATION_LIFETIME;
            let id = insert_invitation(
                &mut tx,
                code,
                role,
                Some(actor),
                returning,
                at.now,
                expires_at,
            )
            .await?;
            // A rejoin invitation is about the person coming back; a new one about the code.
            let target = returning.map_or(AuditTarget::Invitation(id), AuditTarget::Operator);
            let record = AuditRecord::succeeded(at.request_id, actor, AuditAction::OperatorInvited)
                .on(target)
                .with(AuditDetail::Role(role));
            audit::write(&mut tx, &record, at.now).await?;
            tx.commit().await.map_err(db)?;
            Ok(expires_at)
        })
    }

    fn change_role(
        &self,
        actor: Uuid,
        target: Uuid,
        role: Role,
        revision: i64,
        at: At,
    ) -> PortFuture<'_, ()> {
        Box::pin(async move {
            let mut tx = self.begin().await?;
            lock_membership(&mut tx).await?;
            let (actor_now, target_now, owners) = facts(&mut tx, actor, target).await?;
            check_role_change(&actor_now, &target_now, role, revision, owners)?;
            sqlx::query("UPDATE ops_admin.operators SET role=$2,revision=revision+1 WHERE id=$1")
                .bind(target)
                .bind(role.as_str())
                .execute(&mut *tx)
                .await
                .map_err(db)?;
            sessions::revoke_all(&mut tx, target, at.now).await?;
            let record =
                AuditRecord::succeeded(at.request_id, actor, AuditAction::OperatorRoleChanged)
                    .on(AuditTarget::Operator(target))
                    .with(AuditDetail::RoleChange {
                        from: target_now.role,
                        to: role,
                    });
            audit::write(&mut tx, &record, at.now).await?;
            tx.commit().await.map_err(db)
        })
    }

    fn disable(&self, actor: Uuid, target: Uuid, revision: i64, at: At) -> PortFuture<'_, ()> {
        Box::pin(async move {
            let mut tx = self.begin().await?;
            lock_membership(&mut tx).await?;
            let (actor_now, target_now, owners) = facts(&mut tx, actor, target).await?;
            check_disable(&actor_now, &target_now, revision, owners)?;
            sqlx::query("UPDATE ops_admin.operators SET status='disabled',disabled_at=GREATEST(created_at,$2),revision=revision+1 WHERE id=$1")
                .bind(target)
                .bind(at.now)
                .execute(&mut *tx)
                .await
                .map_err(db)?;
            sessions::revoke_all(&mut tx, target, at.now).await?;
            let record =
                AuditRecord::succeeded(at.request_id, actor, AuditAction::OperatorDisabled)
                    .on(AuditTarget::Operator(target));
            audit::write(&mut tx, &record, at.now).await?;
            tx.commit().await.map_err(db)
        })
    }

    fn bootstrap(&self, code: Hash, now: i64) -> PortFuture<'_, i64> {
        Box::pin(async move {
            let mut tx = self.begin().await?;
            lock_membership(&mut tx).await?;
            let owned: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM ops_admin.operators WHERE role='owner' AND status='active')")
                .fetch_one(&mut *tx)
                .await
                .map_err(db)?;
            if owned {
                return Err(AdminError::Conflict);
            }
            // Only the newest code from the host tool stays valid.
            sqlx::query("UPDATE ops_admin.operator_invitations SET expires_at=GREATEST(created_at,LEAST(expires_at,$1)) WHERE created_by IS NULL AND consumed_at IS NULL")
                .bind(now)
                .execute(&mut *tx)
                .await
                .map_err(db)?;
            let expires_at = now + BOOTSTRAP_LIFETIME;
            insert_invitation(&mut tx, code, Role::Owner, None, None, now, expires_at).await?;
            tx.commit().await.map_err(db)?;
            Ok(expires_at)
        })
    }
}
