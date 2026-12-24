use crate::{
    domain::{
        AdminError, AuditAction, AuditRecord, DigestKeys, InvitationCode, MAX_PASSKEYS,
        SecretToken, SessionTimes, display_name, passkey_label, pkce_challenge,
    },
    ports::{
        Admission, At, Ceremony, Credential, CurrentSession, Enrollment, FlowStage, NewFlow,
        NewSession, OidcVerifier, PasskeyVerifier, Store,
    },
};
use serde_json::Value;
use std::sync::Arc;
use uuid::Uuid;

const NONCE: &str = "nonce";
const PKCE: &str = "pkce";

/// Sign-in, enrollment, reauthentication and the operator's own passkeys.
pub struct AccessService {
    store: Arc<dyn Store>,
    oidc: Arc<dyn OidcVerifier>,
    passkeys: Arc<dyn PasskeyVerifier>,
    digests: DigestKeys,
}

pub struct StartedSignIn {
    /// Returned to this browser only, as an HttpOnly cookie.
    pub browser: SecretToken,
    pub authorization_url: String,
}

/// Where the sign-in page continues after the provider redirect.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CallbackResult {
    Passkey,
    Enroll,
    Denied,
    Cancelled,
    Expired,
    Unavailable,
}

impl AccessService {
    pub fn new(
        store: Arc<dyn Store>,
        oidc: Arc<dyn OidcVerifier>,
        passkeys: Arc<dyn PasskeyVerifier>,
        digests: DigestKeys,
    ) -> Self {
        Self {
            store,
            oidc,
            passkeys,
            digests,
        }
    }

    pub async fn start(
        &self,
        invitation: Option<&str>,
        at: At,
    ) -> Result<StartedSignIn, AdminError> {
        let invitation = invitation.map(InvitationCode::parse).transpose()?;
        let (browser, state) = (SecretToken::generate()?, SecretToken::generate()?);
        self.store
            .start_flow(
                NewFlow {
                    id: Uuid::new_v4(),
                    browser: browser.hash(),
                    state: state.hash(),
                    invitation: invitation.map(|code| code.hash()),
                },
                at.now,
            )
            .await?;
        let authorization_url = self.oidc.authorization_url(
            &state.expose(),
            &browser.derive(NONCE),
            &pkce_challenge(&browser.derive(PKCE)),
        );
        Ok(StartedSignIn {
            browser,
            authorization_url,
        })
    }

    /// `code` is none when the provider reported that the person cancelled.
    pub async fn callback(
        &self,
        browser: Option<&SecretToken>,
        state: Option<&str>,
        code: Option<&str>,
        at: At,
    ) -> Result<CallbackResult, AdminError> {
        let (Some(browser), Some(Ok(state))) = (browser, state.map(SecretToken::parse)) else {
            return Ok(CallbackResult::Expired);
        };
        let Some(flow) = self
            .store
            .claim_flow(browser.hash(), state.hash(), at.now)
            .await?
        else {
            return Ok(CallbackResult::Expired);
        };
        let Some(code) = code else {
            self.store.abandon_flow(flow.id).await?;
            return Ok(CallbackResult::Cancelled);
        };
        let proof = self
            .oidc
            .verify(code, &browser.derive(PKCE), &browser.derive(NONCE), at.now)
            .await
            .and_then(|subject| self.digests.digest(&subject));
        match proof {
            Ok(digests) => Ok(match self.store.admit(flow, digests, at).await? {
                Admission::Assert => CallbackResult::Passkey,
                Admission::Register => CallbackResult::Enroll,
                Admission::Refused => CallbackResult::Denied,
            }),
            Err(AdminError::Unavailable) => {
                self.store.abandon_flow(flow.id).await?;
                Ok(CallbackResult::Unavailable)
            }
            Err(_) => {
                self.store.abandon_flow(flow.id).await?;
                self.deny(AuditAction::LoginDenied, None, "identity_rejected", at)
                    .await?;
                Ok(CallbackResult::Denied)
            }
        }
    }

    pub async fn assertion_options(
        &self,
        browser: &SecretToken,
        at: At,
    ) -> Result<Value, AdminError> {
        let flow = self
            .store
            .passkey_flow(browser.hash(), FlowStage::Assert, at.now)
            .await?;
        let challenge = self.passkeys.start_assertion(&flow.credentials)?;
        self.store.save_flow_state(flow.id, challenge.state).await?;
        Ok(challenge.options)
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
        let result = match self.passkeys.finish_assertion(state, response) {
            Ok(credential) => self.store.sign_in(flow.id, credential, session, at).await,
            Err(error) => Err(error),
        };
        self.audit_rejection(result, AuditAction::LoginDenied, flow.operator, at)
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
