use crate::{
    domain::AdminError,
    ports::{OidcVerifier, PortFuture},
};
use jsonwebtoken::{Algorithm, DecodingKey, Validation, jwk::JwkSet};
use serde::Deserialize;
use std::{sync::Mutex, sync::PoisonError, time::Duration};
use url::Url;
use zeroize::Zeroizing;

const ISSUERS: [&str; 2] = ["https://accounts.google.com", "accounts.google.com"];
const MAX_RESPONSE: usize = 128 * 1024;
const KEY_LIFETIME: i64 = 60 * 60;
/// An unknown key id may mean Google rotated its keys, but it must not trigger a request loop.
const KEY_REFRESH_GAP: i64 = 60;
const CLOCK_SKEW: i64 = 60;

pub struct GoogleEndpoints {
    pub authorize: Url,
    pub token: Url,
    pub keys: Url,
}
impl GoogleEndpoints {
    pub fn production() -> Result<Self, AdminError> {
        let url = |value| Url::parse(value).map_err(|_| AdminError::Invalid);
        Ok(Self {
            authorize: url("https://accounts.google.com/o/oauth2/v2/auth")?,
            token: url("https://oauth2.googleapis.com/token")?,
            keys: url("https://www.googleapis.com/oauth2/v3/certs")?,
        })
    }
}

struct CachedKeys {
    keys: JwkSet,
    fetched_at: i64,
}

/// Requests `openid` only: no email, name or picture ever reaches this service.
pub struct GoogleOidc {
    client: reqwest::Client,
    client_id: String,
    client_secret: Zeroizing<String>,
    callback: Url,
    endpoints: GoogleEndpoints,
    keys: Mutex<Option<CachedKeys>>,
}

#[derive(Deserialize)]
struct TokenResponse {
    id_token: Zeroizing<String>,
}
#[derive(Deserialize)]
struct Claims {
    sub: Zeroizing<String>,
    nonce: String,
    exp: i64,
    iat: i64,
    azp: Option<String>,
}

impl GoogleOidc {
    pub fn new(
        client_id: String,
        client_secret: Zeroizing<String>,
        callback: Url,
        endpoints: GoogleEndpoints,
    ) -> Result<Self, AdminError> {
        let client = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .timeout(Duration::from_secs(10))
            .build()
            .map_err(|_| AdminError::Unavailable)?;
        Ok(Self {
            client,
            client_id,
            client_secret,
            callback,
            endpoints,
            keys: Mutex::new(None),
        })
    }

    async fn exchange(&self, code: &str, verifier: &str) -> Result<Zeroizing<String>, AdminError> {
        let form = [
            ("grant_type", "authorization_code"),
            ("code", code),
            ("client_id", self.client_id.as_str()),
            ("client_secret", self.client_secret.as_str()),
            ("redirect_uri", self.callback.as_str()),
            ("code_verifier", verifier),
        ];
        let response = self
            .client
            .post(self.endpoints.token.clone())
            .form(&form)
            .send()
            .await
            .map_err(|_| AdminError::Unavailable)?;
        // 4xx is Google rejecting this code; anything else is an outage.
        if response.status().is_client_error() {
            return Err(AdminError::Forbidden);
        }
        let body = Zeroizing::new(bounded_body(response).await?);
        serde_json::from_slice::<TokenResponse>(&body)
            .map(|token| token.id_token)
            .map_err(|_| AdminError::Unavailable)
    }

    async fn key(&self, id: &str, now: i64) -> Result<DecodingKey, AdminError> {
        if let Some((found, age)) = self.cached(id, now) {
            match found {
                Some(key) if age < KEY_LIFETIME => return Ok(key),
                None if age < KEY_REFRESH_GAP => return Err(AdminError::Forbidden),
                _ => {}
            }
        }
        let response = self
            .client
            .get(self.endpoints.keys.clone())
            .send()
            .await
            .map_err(|_| AdminError::Unavailable)?;
        let keys: JwkSet = serde_json::from_slice(&bounded_body(response).await?)
            .map_err(|_| AdminError::Unavailable)?;
        *self.keys.lock().unwrap_or_else(PoisonError::into_inner) = Some(CachedKeys {
            keys,
            fetched_at: now,
        });
        self.cached(id, now)
            .and_then(|(key, _)| key)
            .ok_or(AdminError::Forbidden)
    }

    fn cached(&self, id: &str, now: i64) -> Option<(Option<DecodingKey>, i64)> {
        let cache = self.keys.lock().unwrap_or_else(PoisonError::into_inner);
        cache.as_ref().map(|cache| {
            let key = cache
                .keys
                .find(id)
                .and_then(|key| DecodingKey::from_jwk(key).ok());
            (key, now - cache.fetched_at)
        })
    }

    async fn verify_token(
        &self,
        token: &str,
        nonce: &str,
        now: i64,
    ) -> Result<Zeroizing<String>, AdminError> {
        let header = jsonwebtoken::decode_header(token).map_err(|_| AdminError::Forbidden)?;
        let id = header.kid.ok_or(AdminError::Forbidden)?;
        let key = self.key(&id, now).await?;
        // The algorithm is fixed here; the token's own header never selects it.
        let mut validation = Validation::new(Algorithm::RS256);
        validation.set_audience(&[&self.client_id]);
        validation.set_issuer(&ISSUERS);
        validation.set_required_spec_claims(&["exp", "aud", "iss", "sub"]);
        // Expiry is checked below against the injected clock.
        validation.validate_exp = false;
        let claims = jsonwebtoken::decode::<Claims>(token, &key, &validation)
            .map_err(|_| AdminError::Forbidden)?
            .claims;
        let current = claims.exp > now - CLOCK_SKEW && claims.iat <= now + CLOCK_SKEW;
        let addressed = claims.azp.is_none_or(|azp| azp == self.client_id);
        if !current || !addressed || claims.nonce != nonce {
            return Err(AdminError::Forbidden);
        }
        Ok(claims.sub)
    }
}

async fn bounded_body(mut response: reqwest::Response) -> Result<Vec<u8>, AdminError> {
    if !response.status().is_success() {
        return Err(AdminError::Unavailable);
    }
    let mut body = Vec::new();
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|_| AdminError::Unavailable)?
    {
        if body.len() + chunk.len() > MAX_RESPONSE {
            return Err(AdminError::Unavailable);
        }
        body.extend_from_slice(&chunk);
    }
    Ok(body)
}

impl OidcVerifier for GoogleOidc {
    fn authorization_url(&self, state: &str, nonce: &str, challenge: &str) -> String {
        let mut url = self.endpoints.authorize.clone();
        url.query_pairs_mut()
            .append_pair("client_id", &self.client_id)
            .append_pair("redirect_uri", self.callback.as_str())
            .append_pair("response_type", "code")
            .append_pair("scope", "openid")
            .append_pair("state", state)
            .append_pair("nonce", nonce)
            .append_pair("code_challenge", challenge)
            .append_pair("code_challenge_method", "S256")
            .append_pair("prompt", "select_account");
        url.into()
    }
    fn verify<'a>(
        &'a self,
        code: &'a str,
        verifier: &'a str,
        nonce: &'a str,
        now: i64,
    ) -> PortFuture<'a, Zeroizing<String>> {
        Box::pin(async move {
            let token = self.exchange(code, verifier).await?;
            self.verify_token(&token, nonce, now).await
        })
    }
}
