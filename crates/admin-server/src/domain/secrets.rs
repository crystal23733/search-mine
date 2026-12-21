use super::AdminError;
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use hmac::{Hmac, KeyInit, Mac};
use sha2::{Digest, Sha256};
use zeroize::{Zeroize, Zeroizing};

/// 256 random bits. Only the hash is ever stored.
pub struct SecretToken(Zeroizing<[u8; 32]>);
impl SecretToken {
    pub fn generate() -> Result<Self, AdminError> {
        let mut bytes = Zeroizing::new([0; 32]);
        getrandom::fill(bytes.as_mut_slice()).map_err(|_| AdminError::Unavailable)?;
        Ok(Self(bytes))
    }
    pub fn parse(value: &str) -> Result<Self, AdminError> {
        if value.len() != 43 {
            return Err(AdminError::Invalid);
        }
        let mut bytes = Zeroizing::new([0; 32]);
        URL_SAFE_NO_PAD
            .decode_slice(value, bytes.as_mut_slice())
            .map_err(|_| AdminError::Invalid)?;
        Ok(Self(bytes))
    }
    pub fn expose(&self) -> Zeroizing<String> {
        Zeroizing::new(URL_SAFE_NO_PAD.encode(self.0.as_slice()))
    }
    pub fn hash(&self) -> [u8; 32] {
        Sha256::digest(self.0.as_slice()).into()
    }
    /// A value for one purpose that reveals neither the token nor the values for other purposes.
    pub fn derive(&self, purpose: &str) -> Zeroizing<String> {
        let mut mac = keyed(&self.0);
        mac.update(b"liar.operator.flow.v1/");
        mac.update(purpose.as_bytes());
        Zeroizing::new(URL_SAFE_NO_PAD.encode(mac.finalize().into_bytes()))
    }
}

fn keyed(key: &[u8; 32]) -> Hmac<Sha256> {
    // HMAC pads short keys with zeros up to the 64-byte block, so this cannot fail.
    let mut block = Zeroizing::new([0; 64]);
    block[..32].copy_from_slice(key);
    Hmac::<Sha256>::new((&*block).into())
}

pub fn pkce_challenge(verifier: &str) -> String {
    URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()))
}

/// 100 random bits written with characters that are hard to confuse when retyped.
pub struct InvitationCode(Zeroizing<String>);
impl InvitationCode {
    const ALPHABET: &[u8; 32] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
    const LENGTH: usize = 20;

    pub fn generate() -> Result<Self, AdminError> {
        let mut bytes = Zeroizing::new([0; Self::LENGTH]);
        getrandom::fill(bytes.as_mut_slice()).map_err(|_| AdminError::Unavailable)?;
        Ok(Self(Zeroizing::new(
            bytes
                .iter()
                .map(|byte| char::from(Self::ALPHABET[usize::from(byte & 31)]))
                .collect(),
        )))
    }
    pub fn parse(value: &str) -> Result<Self, AdminError> {
        if value.len() > 64 {
            return Err(AdminError::InvitationInvalid);
        }
        let code: String = value
            .chars()
            .filter(|c| !c.is_whitespace() && *c != '-')
            .map(|c| c.to_ascii_uppercase())
            .collect();
        if code.len() != Self::LENGTH || !code.bytes().all(|b| Self::ALPHABET.contains(&b)) {
            return Err(AdminError::InvitationInvalid);
        }
        Ok(Self(Zeroizing::new(code)))
    }
    pub fn expose(&self) -> Zeroizing<String> {
        let mut shown = Zeroizing::new(String::with_capacity(Self::LENGTH + 3));
        for (index, letter) in self.0.chars().enumerate() {
            if index > 0 && index % 5 == 0 {
                shown.push('-');
            }
            shown.push(letter);
        }
        shown
    }
    pub fn hash(&self) -> [u8; 32] {
        let mut digest = Sha256::new();
        digest.update(b"liar.operator.invitation.v1/");
        digest.update(self.0.as_bytes());
        digest.finalize().into()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SubjectDigest {
    pub version: i32,
    pub value: [u8; 32],
}

/// Keys used only for operator identities, never shared with game accounts.
pub struct DigestKeys {
    current: i32,
    keys: Vec<(i32, Zeroizing<[u8; 32]>)>,
}
impl DigestKeys {
    pub fn new(current: i32, keys: Vec<(i32, [u8; 32])>) -> Result<Self, AdminError> {
        let mut stored: Vec<(i32, Zeroizing<[u8; 32]>)> = Vec::new();
        let mut valid = (1..=4).contains(&keys.len());
        for (version, mut key) in keys {
            valid &= version > 0 && key != [0; 32] && stored.iter().all(|(v, _)| *v != version);
            stored.push((version, Zeroizing::new(key)));
            key.zeroize();
        }
        if !valid || stored.iter().all(|(version, _)| *version != current) {
            return Err(AdminError::Invalid);
        }
        stored.sort_by_key(|(version, _)| *version != current);
        Ok(Self {
            current,
            keys: stored,
        })
    }
    pub fn current(&self) -> i32 {
        self.current
    }
    /// The current key's digest comes first; older versions exist only while keys rotate.
    pub fn digest(&self, subject: &str) -> Result<Vec<SubjectDigest>, AdminError> {
        // OpenID Connect limits `sub` to 255 ASCII characters.
        if subject.is_empty()
            || subject.len() > 255
            || !subject.bytes().all(|b| b.is_ascii_graphic())
        {
            return Err(AdminError::Invalid);
        }
        Ok(self
            .keys
            .iter()
            .map(|(version, key)| {
                let mut mac = keyed(key);
                mac.update(b"liar.operator.subject.v1/google/");
                mac.update(subject.as_bytes());
                SubjectDigest {
                    version: *version,
                    value: mac.finalize().into_bytes().into(),
                }
            })
            .collect())
    }
}
