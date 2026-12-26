use crate::{
    domain::{AdminError, InvitationCode},
    ports::{At, AuditQuery, CurrentSession, Store},
};
use liar_admin_protocol::{AuditPage, InvitationView, Role};
use liar_ops_protocol::Permission;
use std::sync::Arc;
use uuid::Uuid;

const AUDIT_PAGE: usize = 50;

/// Operator membership and the audit trail.
pub struct AdministrationService {
    store: Arc<dyn Store>,
}
impl AdministrationService {
    pub fn new(store: Arc<dyn Store>) -> Self {
        Self { store }
    }

    pub async fn invite(
        &self,
        session: &CurrentSession,
        role: Role,
        returning: Option<Uuid>,
        at: At,
    ) -> Result<InvitationView, AdminError> {
        let code = InvitationCode::generate()?;
        let expires_at = self
            .store
            .invite(session.operator_id, code.hash(), role, returning, at)
            .await?;
        Ok(InvitationView {
            code: code.expose().to_string(),
            role,
            expires_at,
        })
    }

    /// Operators below `ReadAllAudit` only ever see their own rows, whatever they ask for.
    pub async fn audit(
        &self,
        session: &CurrentSession,
        mut query: AuditQuery,
    ) -> Result<AuditPage, AdminError> {
        if !session.role.allows(Permission::ReadAllAudit) {
            query.operator = Some(session.operator_id);
        }
        let mut events = self.store.page(query, AUDIT_PAGE as i64 + 1).await?;
        let next_before = (events.len() > AUDIT_PAGE).then(|| events[AUDIT_PAGE - 1].id);
        events.truncate(AUDIT_PAGE);
        Ok(AuditPage {
            events,
            next_before,
        })
    }
}
