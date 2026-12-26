use crate::{
    domain::{
        AdminError, AuditAction, AuditRecord, InvitationCode, MAX_PASSKEYS, SecretToken,
        SessionTimes, display_name, passkey_label,
    },
    ports::{
        At, Ceremony, Credential, CurrentSession, Enrollment, FlowStage, FlowStart, NewFlow,
        NewSession, PasskeyVerifier, Store,
    },
};
use serde_json::Value;
use std::sync::Arc;
use uuid::Uuid;

/// Sign-in, enrollment, reauthentication and the operator's own passkeys.
pub struct AccessService {
    store: Arc<dyn Store>,
    passkeys: Arc<dyn PasskeyVerifier>,
}

/// A flow bound to the browser that started it.
pub struct Started<T> {
    /// Returned to this browser only, as an HttpOnly cookie.
    pub browser: SecretToken,
    pub value: T,
}

impl AccessService {
    pub fn new(store: Arc<dyn Store>, passkeys: Arc<dyn PasskeyVerifier>) -> Self {
        Self { store, passkeys }
    }

    async fn start(&self, start: FlowStart, at: At) -> Result<SecretToken, AdminError> {
        let browser = SecretToken::generate()?;
        self.store
            .start_flow(
                NewFlow {
                    id: Uuid::new_v4(),
                    browser: browser.hash(),
                    start,
                },
                at.now,
            )
            .await?;
        Ok(browser)
    }

    /// Checks the invitation and opens its enrollment; nothing about anyone is known yet.
    pub async fn redeem(&self, code: &str, at: At) -> Result<SecretToken, AdminError> {
        let code = InvitationCode::parse(code)?;
        self.start(FlowStart::Enroll(code.hash()), at).await
    }

    /// A sign-in that names nobody: whichever stored passkey answers decides who it is.
    pub async fn assertion_options(&self, at: At) -> Result<Started<Value>, AdminError> {
        let challenge = self.passkeys.start_discovery()?;
        let browser = self.start(FlowStart::SignIn(challenge.state), at).await?;
        Ok(Started {
            browser,
            value: challenge.options,
        })
    }

    pub async fn sign_in(
        &self,
        browser: &SecretToken,
        response: Value,
        at: At,
    ) -> Result<SecretToken, AdminError> {
        let (flow, state) = self
            .store
            .take_flow_state(browser.hash(), FlowStage::Assert, at.now)
            .await?;
        let (token, session) = new_session(at.now)?;
        // The claimed operator is named in the audit only once their stored passkey verified.
        let mut verified = None;
        let result = async {
            let (operator, id) = self.passkeys.identify(&response)?;
            let stored = self
                .store
                .passkey(operator, id)
                .await?
                .ok_or(AdminError::PasskeyRejected)?;
            let credential = self.passkeys.finish_discovery(state, response, stored)?;
            verified = Some(operator);
            self.store
                .sign_in(flow.id, operator, credential, session, at)
                .await
        }
        .await;
        self.audit_rejection(result, AuditAction::LoginDenied, verified, at)
            .await?;
        Ok(token)
    }

    pub async fn enrollment_options(
        &self,
        browser: &SecretToken,
        name: &str,
        at: At,
    ) -> Result<Value, AdminError> {
        let name = display_name(name)?;
        let flow = self
            .store
            .passkey_flow(browser.hash(), FlowStage::Register, at.now)
            .await?;
        // The flow id becomes a new operator's id, which the authenticator stores as the user
        // handle; a returning operator keeps the id they had.
        let user = flow.operator.unwrap_or(flow.id);
        let challenge = self.passkeys.start_registration(user, &name, &[])?;
        self.store.save_flow_state(flow.id, challenge.state).await?;
        Ok(challenge.options)
    }

    pub async fn enroll(
        &self,
        browser: &SecretToken,
        name: &str,
        label: &str,
        response: Value,
        at: At,
    ) -> Result<SecretToken, AdminError> {
        let (display_name, passkey_label) = (display_name(name)?, passkey_label(label)?);
        let (flow, state) = self
            .store
            .take_flow_state(browser.hash(), FlowStage::Register, at.now)
            .await?;
        let credential = self.passkeys.finish_registration(state, response)?;
        let (token, session) = new_session(at.now)?;
        self.store
            .enroll(
                Enrollment {
                    flow: flow.id,
                    display_name,
                    passkey_label,
                    credential,
                    session,
                },
                at,
            )
            .await?;
        Ok(token)
    }

    pub async fn reauth_options(
        &self,
        session: &CurrentSession,
        at: At,
    ) -> Result<Value, AdminError> {
        let credentials = self.store.credentials(session.operator_id).await?;
        let challenge = self.passkeys.start_assertion(&credentials)?;
        self.store
            .begin_ceremony(session.id, Ceremony::Reauth, challenge.state, at.now)
            .await?;
        Ok(challenge.options)
    }

    pub async fn reauthenticate(
        &self,
        session: &CurrentSession,
        response: Value,
        at: At,
    ) -> Result<(), AdminError> {
        let state = self
            .store
            .take_ceremony(session.id, Ceremony::Reauth, at.now)
            .await?;
        let result = match self.passkeys.finish_assertion(state, response) {
            Ok(credential) => self.store.reauthenticate(session, credential, at).await,
            Err(error) => Err(error),
        };
        self.audit_rejection(
            result,
            AuditAction::ReauthDenied,
            Some(session.operator_id),
            at,
        )
        .await
    }

    pub async fn passkey_options(
        &self,
        session: &CurrentSession,
        at: At,
    ) -> Result<Value, AdminError> {
        let existing = self.store.credentials(session.operator_id).await?;
        if existing.len() as i64 >= MAX_PASSKEYS {
            return Err(AdminError::LimitReached);
        }
        let challenge = self.passkeys.start_registration(
            session.operator_id,
            &session.display_name,
            &existing,
        )?;
        self.store
            .begin_ceremony(session.id, Ceremony::PasskeyAdd, challenge.state, at.now)
            .await?;
        Ok(challenge.options)
    }

    pub async fn add_passkey(
        &self,
        session: &CurrentSession,
        label: &str,
        response: Value,
        at: At,
    ) -> Result<(), AdminError> {
        let label = passkey_label(label)?;
        let state = self
            .store
            .take_ceremony(session.id, Ceremony::PasskeyAdd, at.now)
            .await?;
        let credential: Credential = self.passkeys.finish_registration(state, response)?;
        self.store
            .add_passkey(session.operator_id, label, credential, at)
            .await
    }

    async fn audit_rejection(
        &self,
        result: Result<(), AdminError>,
        action: AuditAction,
        operator: Option<Uuid>,
        at: At,
    ) -> Result<(), AdminError> {
        if result == Err(AdminError::PasskeyRejected) {
            self.deny(action, operator, "passkey_rejected", at).await?;
        }
        result
    }

    async fn deny(
        &self,
        action: AuditAction,
        operator: Option<Uuid>,
        reason: &'static str,
        at: At,
    ) -> Result<(), AdminError> {
        let record = AuditRecord::denied(at.request_id, operator, action, reason);
        self.store.append(record, at.now).await
    }
}

fn new_session(now: i64) -> Result<(SecretToken, NewSession), AdminError> {
    let token = SecretToken::generate()?;
    let session = NewSession {
        id: Uuid::new_v4(),
        token: token.hash(),
        times: SessionTimes::start(now),
    };
    Ok((token, session))
}
