use super::AdminError;
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use sha2::{Digest, Sha256};
use zeroize::Zeroizing;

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
