use crate::{
    domain::{
        AdminError, AuditAction, AuditRecord, AuditTarget, Decision, RateLimiter, SecretToken,
        authorize,
    },
    ports::{At, Clock, CurrentSession, Store},
};
use liar_ops_protocol::Permission;
use std::sync::Arc;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum RequestKind {
    Query,
    Command,
}

/// The order every authenticated request passes: session, rate, role, recent assertion.
pub struct Gate {
    store: Arc<dyn Store>,
    clock: Arc<dyn Clock>,
    sign_ins: RateLimiter,
    queries: RateLimiter,
    commands: RateLimiter,
    anonymous_audits: RateLimiter,
}
impl Gate {
    pub fn new(store: Arc<dyn Store>, clock: Arc<dyn Clock>) -> Self {
        Self {
            store,
            clock,
            sign_ins: RateLimiter::new(10, 10 * 60),
            queries: RateLimiter::new(5, 1),
            commands: RateLimiter::new(30, 60 * 60),
            anonymous_audits: RateLimiter::new(60, 10 * 60),
        }
    }

    pub fn at(&self) -> At {
        At {
            request_id: uuid::Uuid::new_v4(),
            now: self.clock.now(),
        }
    }

    pub async fn admit(
        &self,
        token: Option<&SecretToken>,
        permission: Permission,
        kind: RequestKind,
        background: bool,
        at: At,
    ) -> Result<CurrentSession, AdminError> {
        let token = token.ok_or(AdminError::Unauthenticated)?;
        let session = self
            .store
            .resolve(token.hash(), at.now, !background)
            .await?
            .ok_or(AdminError::Unauthenticated)?;
        let limiter = match kind {
            RequestKind::Query => &self.queries,
            RequestKind::Command => &self.commands,
        };
        let target = AuditTarget::Permission(permission.as_str());
        if let Decision::Denied { first } = limiter.check(&session.operator_id.to_string(), at.now)
        {
            if first {
                self.refuse(&session, "rate_limited", target, at).await?;
            }
            return Err(AdminError::RateLimited);
        }
        self.require(&session, permission, at).await?;
        Ok(session)
    }

    /// A further permission for a request already admitted, once its target is known.
    pub async fn require(
        &self,
        session: &CurrentSession,
        permission: Permission,
        at: At,
    ) -> Result<(), AdminError> {
        let result = authorize(session.role, permission, session.last_reauth_at, at.now);
        if result == Err(AdminError::Forbidden) {
            let target = AuditTarget::Permission(permission.as_str());
            self.refuse(session, "role_required", target, at).await?;
        }
        result
    }

    /// Limits sign-in attempts by source address, which stays in memory.
    pub async fn admit_sign_in(&self, source: &str, at: At) -> Result<(), AdminError> {
        match self.sign_ins.check(source, at.now) {
            Decision::Allowed => Ok(()),
            Decision::Denied { first } => {
                if first {
                    self.refuse_anonymous("rate_limited", at).await?;
                }
                Err(AdminError::RateLimited)
            }
        }
    }

    pub async fn refuse_origin(&self, at: At) -> Result<(), AdminError> {
        self.refuse_anonymous("origin_rejected", at).await
    }

    async fn refuse(
        &self,
        session: &CurrentSession,
        reason: &'static str,
        target: AuditTarget,
        at: At,
    ) -> Result<(), AdminError> {
        let record = AuditRecord::denied(
            at.request_id,
            Some(session.operator_id),
            AuditAction::RequestDenied,
            reason,
        );
        self.store.append(record.on(target), at.now).await
    }

    /// Unauthenticated noise is audited, but a flood of it cannot fill the table.
    async fn refuse_anonymous(&self, reason: &'static str, at: At) -> Result<(), AdminError> {
        if self.anonymous_audits.check("", at.now) != Decision::Allowed {
            return Ok(());
        }
        let record = AuditRecord::denied(at.request_id, None, AuditAction::RequestDenied, reason);
        self.store.append(record, at.now).await
    }
}
