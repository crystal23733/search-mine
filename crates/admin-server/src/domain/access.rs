use super::AdminError;
use liar_ops_protocol::{Permission, Role};
use uuid::Uuid;

pub const SESSION_IDLE: i64 = 30 * 60;
pub const SESSION_ABSOLUTE: i64 = 12 * 60 * 60;
pub const REAUTH_WINDOW: i64 = 5 * 60;
pub const FLOW_LIFETIME: i64 = 5 * 60;
pub const BOOTSTRAP_LIFETIME: i64 = 30 * 60;
pub const INVITATION_LIFETIME: i64 = 24 * 60 * 60;
pub const MAX_PASSKEYS: i64 = 5;

/// The facts a role decision depends on, read under a row lock.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Operator {
    pub id: Uuid,
    pub role: Role,
    pub active: bool,
    pub revision: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SessionTimes {
    pub created_at: i64,
    pub idle_expires_at: i64,
    pub absolute_expires_at: i64,
}
impl SessionTimes {
    pub fn start(now: i64) -> Self {
        Self {
            created_at: now,
            idle_expires_at: now + SESSION_IDLE,
            absolute_expires_at: now + SESSION_ABSOLUTE,
        }
    }
    pub fn live(&self, now: i64) -> bool {
        self.created_at <= now && now < self.idle_expires_at && now < self.absolute_expires_at
    }
    pub fn touch(self, now: i64) -> Self {
        Self {
            idle_expires_at: (now + SESSION_IDLE).min(self.absolute_expires_at),
            ..self
        }
    }
}

pub fn reauth_until(last_reauth_at: Option<i64>, now: i64) -> Option<i64> {
    last_reauth_at
        .filter(|at| *at <= now && now - at < REAUTH_WINDOW)
        .map(|at| at + REAUTH_WINDOW)
}

pub fn authorize(
    role: Role,
    permission: Permission,
    last_reauth_at: Option<i64>,
    now: i64,
) -> Result<(), AdminError> {
    if !role.allows(permission) {
        return Err(AdminError::Forbidden);
    }
    if permission.requires_reauth() && reauth_until(last_reauth_at, now).is_none() {
        return Err(AdminError::ReauthRequired);
    }
    Ok(())
}

/// `active_owners` counts the locked rows, including the target when it is one of them.
pub fn check_role_change(
    actor: &Operator,
    target: &Operator,
    role: Role,
    revision: i64,
    active_owners: usize,
) -> Result<(), AdminError> {
    if actor.id == target.id {
        return Err(AdminError::Forbidden);
    }
    check_target(actor, target, revision)?;
    if target.role == role {
        return Err(AdminError::Invalid);
    }
    keep_an_owner(target, active_owners)
}

pub fn check_disable(
    actor: &Operator,
    target: &Operator,
    revision: i64,
    active_owners: usize,
) -> Result<(), AdminError> {
    check_target(actor, target, revision)?;
    keep_an_owner(target, active_owners)
}

fn check_target(actor: &Operator, target: &Operator, revision: i64) -> Result<(), AdminError> {
    if !actor.active || !actor.role.allows(Permission::ManageOperators) {
        return Err(AdminError::Forbidden);
    }
    if !target.active || target.revision != revision {
        return Err(AdminError::Conflict);
    }
    Ok(())
}

fn keep_an_owner(target: &Operator, active_owners: usize) -> Result<(), AdminError> {
    if target.role == Role::Owner && active_owners < 2 {
        return Err(AdminError::LastOwner);
    }
    Ok(())
}
