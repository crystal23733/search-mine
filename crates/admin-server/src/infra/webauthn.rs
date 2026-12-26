use crate::{
    domain::AdminError,
    ports::{Challenge, Credential, PasskeyVerifier},
};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::Value;
use url::Url;
use uuid::Uuid;
use webauthn_rs::prelude::{
    DiscoverableAuthentication, Passkey, PasskeyAuthentication, PasskeyRegistration,
    PublicKeyCredential, RegisterPublicKeyCredential, Webauthn, WebauthnBuilder,
};

/// The library's passkey flows always require user verification.
pub struct WebauthnPasskeys(Webauthn);
impl WebauthnPasskeys {
    pub fn new(origin: &Url) -> Result<Self, AdminError> {
        let host = origin.host_str().ok_or(AdminError::Invalid)?;
        WebauthnBuilder::new(host, origin)
            .and_then(|builder| builder.rp_name("Liar Minesweeper 운영자").build())
            .map(Self)
            .map_err(|_| AdminError::Invalid)
    }
}

/// The credentials travel with the server-side state so the counters can be updated from it.
#[derive(Serialize, Deserialize)]
struct AssertionState {
    pending: PasskeyAuthentication,
    passkeys: Vec<Passkey>,
}

impl PasskeyVerifier for WebauthnPasskeys {
    fn start_registration(
        &self,
        operator: Uuid,
        name: &str,
        existing: &[Value],
    ) -> Result<Challenge, AdminError> {
        let exclude = stored(existing)?
            .iter()
            .map(|passkey| passkey.cred_id().clone())
            .collect();
        let (options, state) = self
            .0
            .start_passkey_registration(operator, name, name, Some(exclude))
            .map_err(|_| AdminError::Unavailable)?;
        // Signing in names nobody, so the authenticator has to keep the credential and the user
        // handle. The library only discourages that; the state does not depend on it.
        let mut options = json(&options)?;
        let selection = &mut options["publicKey"]["authenticatorSelection"];
        selection["residentKey"] = Value::from("required");
        selection["requireResidentKey"] = Value::from(true);
        challenge(&options, &state)
    }

    fn finish_registration(&self, state: Value, response: Value) -> Result<Credential, AdminError> {
        let state: PasskeyRegistration = kept(state)?;
        let response: RegisterPublicKeyCredential = answered(response)?;
        let passkey = self
            .0
            .finish_passkey_registration(&response, &state)
            .map_err(|_| AdminError::PasskeyRejected)?;
        credential(&passkey)
    }

    fn start_assertion(&self, credentials: &[Value]) -> Result<Challenge, AdminError> {
        let passkeys = stored(credentials)?;
        let (options, pending) = self
            .0
            .start_passkey_authentication(&passkeys)
            .map_err(|_| AdminError::Unavailable)?;
        challenge(&options, &AssertionState { pending, passkeys })
    }

    fn finish_assertion(&self, state: Value, response: Value) -> Result<Credential, AdminError> {
        let AssertionState {
            pending,
            mut passkeys,
        } = kept(state)?;
        let response: PublicKeyCredential = answered(response)?;
        let result = self
            .0
            .finish_passkey_authentication(&response, &pending)
            .map_err(|_| AdminError::PasskeyRejected)?;
        let passkey = passkeys
            .iter_mut()
            .find(|passkey| passkey.cred_id() == result.cred_id())
            .ok_or(AdminError::PasskeyRejected)?;
        passkey.update_credential(&result);
        credential(passkey)
    }

    fn start_discovery(&self) -> Result<Challenge, AdminError> {
        let (mut options, state) = self
            .0
            .start_discoverable_authentication()
            .map_err(|_| AdminError::Unavailable)?;
        // The sign-in is a button press, not a prompt in a username field.
        options.mediation = None;
        challenge(&options, &state)
    }

    fn identify(&self, response: &Value) -> Result<(Uuid, Vec<u8>), AdminError> {
        let response: PublicKeyCredential = answered(response.clone())?;
        let (operator, credential) = self
            .0
            .identify_discoverable_authentication(&response)
            .map_err(|_| AdminError::PasskeyRejected)?;
        Ok((operator, credential.to_vec()))
    }

    fn finish_discovery(
        &self,
        state: Value,
        response: Value,
        stored: Value,
    ) -> Result<Credential, AdminError> {
        let state: DiscoverableAuthentication = kept(state)?;
        let response: PublicKeyCredential = answered(response)?;
        let mut passkey: Passkey = kept(stored)?;
        let result = self
            .0
            .finish_discoverable_authentication_v2(&response, state, &passkey)
            .map_err(|_| AdminError::PasskeyRejected)?;
        passkey.update_credential(&result);
        credential(&passkey)
    }
}

fn stored(values: &[Value]) -> Result<Vec<Passkey>, AdminError> {
    values.iter().cloned().map(kept).collect()
}
/// Data this service wrote itself; failing to read it back is our fault, not the caller's.
fn kept<T: DeserializeOwned>(value: Value) -> Result<T, AdminError> {
    serde_json::from_value(value).map_err(|_| AdminError::Unavailable)
}
fn answered<T: DeserializeOwned>(value: Value) -> Result<T, AdminError> {
    serde_json::from_value(value).map_err(|_| AdminError::PasskeyRejected)
}
fn json(value: &impl Serialize) -> Result<Value, AdminError> {
    serde_json::to_value(value).map_err(|_| AdminError::Unavailable)
}
fn challenge(options: &impl Serialize, state: &impl Serialize) -> Result<Challenge, AdminError> {
    Ok(Challenge {
        options: json(options)?,
        state: json(state)?,
    })
}
fn credential(passkey: &Passkey) -> Result<Credential, AdminError> {
    Ok(Credential {
        id: passkey.cred_id().to_vec(),
        record: json(passkey)?,
    })
}
