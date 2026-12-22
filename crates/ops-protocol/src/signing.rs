//! Request signatures for the game server's private operations listener.
//! Both processes sign and check with this one implementation.
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use hmac::{Hmac, KeyInit, Mac};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::fmt::{self, Debug, Write};
use zeroize::{Zeroize, ZeroizeOnDrop, Zeroizing};

pub const KEY_HEADER: &str = "x-ops-key";
pub const ISSUED_AT_HEADER: &str = "x-ops-issued-at";
pub const REQUEST_ID_HEADER: &str = "x-ops-request-id";
pub const SIGNATURE_HEADER: &str = "x-ops-signature";
/// How far the sender's clock may be from the receiver's, either way.
pub const MAX_SKEW_SECONDS: i64 = 30;
const CONTEXT: &str = "liar-ops/1";
/// One key in use and, during a rotation, the one before it.
const MAX_KEYS: usize = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KeyFileError;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rejection {
    Malformed,
    UnknownKey,
    Expired,
    Mismatch,
}

#[derive(Deserialize, Zeroize, ZeroizeOnDrop)]
#[serde(deny_unknown_fields)]
struct KeyFile {
    current: u32,
    keys: Vec<KeyEntry>,
}

#[derive(Deserialize, Zeroize)]
#[serde(deny_unknown_fields)]
struct KeyEntry {
    version: u32,
    key: String,
}

/// The shared `ops_keys` file: the current version signs, every listed version verifies.
pub struct OpsKeys {
    current: u32,
    keys: Vec<(u32, Zeroizing<[u8; 32]>)>,
}

impl Debug for OpsKeys {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("OpsKeys")
            .field("current", &self.current)
            .field("versions", &self.versions())
            .finish()
    }
}

/// What a signature covers besides its own headers.
#[derive(Clone, Copy, Debug)]
pub struct Request<'a> {
    pub method: &'a str,
    /// Path and query exactly as sent, starting with `/`.
    pub target: &'a str,
    pub body: &'a [u8],
}

/// Header values to send, in the order of [`Signed::headers`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Signed {
    pub key: String,
    pub issued_at: String,
    pub request_id: String,
    pub signature: String,
}

impl Signed {
    pub fn headers(&self) -> [(&'static str, &str); 4] {
        [
            (KEY_HEADER, &self.key),
            (ISSUED_AT_HEADER, &self.issued_at),
            (REQUEST_ID_HEADER, &self.request_id),
            (SIGNATURE_HEADER, &self.signature),
        ]
    }
}

/// Header values as received; a missing header is `None`.
#[derive(Clone, Copy, Debug, Default)]
pub struct Presented<'a> {
    pub key: Option<&'a str>,
    pub issued_at: Option<&'a str>,
    pub request_id: Option<&'a str>,
    pub signature: Option<&'a str>,
}

impl OpsKeys {
    pub fn parse(text: &str) -> Result<Self, KeyFileError> {
        let file: KeyFile = serde_json::from_str(text).map_err(|_| KeyFileError)?;
        if file.keys.is_empty() || file.keys.len() > MAX_KEYS {
            return Err(KeyFileError);
        }
        let mut keys = Vec::with_capacity(file.keys.len());
        for entry in &file.keys {
            if entry.version == 0 || keys.iter().any(|(version, _)| *version == entry.version) {
                return Err(KeyFileError);
            }
            let bytes = Zeroizing::new(
                URL_SAFE_NO_PAD
                    .decode(&entry.key)
                    .map_err(|_| KeyFileError)?,
            );
            let key: [u8; 32] = bytes.as_slice().try_into().map_err(|_| KeyFileError)?;
            keys.push((entry.version, Zeroizing::new(key)));
        }
        if !keys.iter().any(|(version, _)| *version == file.current) {
            return Err(KeyFileError);
        }
        Ok(Self {
            current: file.current,
            keys,
        })
    }

    pub fn current(&self) -> u32 {
        self.current
    }

    pub fn versions(&self) -> Vec<u32> {
        self.keys.iter().map(|(version, _)| *version).collect()
    }

    /// Signs with the current key. `request_id` is a lowercase UUID the caller made.
    pub fn sign(
        &self,
        request: Request<'_>,
        issued_at: i64,
        request_id: &str,
    ) -> Result<Signed, Rejection> {
        if !well_formed(request) || !is_request_id(request_id) {
            return Err(Rejection::Malformed);
        }
        let issued_at = issued_at.to_string();
        let mac = self.mac(self.current, request, &issued_at, request_id)?;
        Ok(Signed {
            key: self.current.to_string(),
            issued_at,
            request_id: request_id.to_owned(),
            signature: hex(&mac.finalize().into_bytes()),
        })
    }

    pub fn verify(
        &self,
        request: Request<'_>,
        presented: Presented<'_>,
        now: i64,
    ) -> Result<(), Rejection> {
        let (Some(key), Some(issued_at), Some(request_id), Some(signature)) = (
            presented.key,
            presented.issued_at,
            presented.request_id,
            presented.signature,
        ) else {
            return Err(Rejection::Malformed);
        };
        let version = decimal(key, 10).ok_or(Rejection::Malformed)?;
        let issued = issued(issued_at).ok_or(Rejection::Malformed)?;
        let signature = unhex(signature).ok_or(Rejection::Malformed)?;
        if !well_formed(request) || !is_request_id(request_id) {
            return Err(Rejection::Malformed);
        }
        let version = u32::try_from(version).map_err(|_| Rejection::UnknownKey)?;
        if !self.keys.iter().any(|(known, _)| *known == version) {
            return Err(Rejection::UnknownKey);
        }
        if now.abs_diff(issued) > MAX_SKEW_SECONDS.unsigned_abs() {
            return Err(Rejection::Expired);
        }
        self.mac(version, request, issued_at, request_id)?
            .verify_slice(&signature)
            .map_err(|_| Rejection::Mismatch)
    }

    fn mac(
        &self,
        version: u32,
        request: Request<'_>,
        issued_at: &str,
        request_id: &str,
    ) -> Result<Hmac<Sha256>, Rejection> {
        let (_, key) = self
            .keys
            .iter()
            .find(|(known, _)| *known == version)
            .ok_or(Rejection::UnknownKey)?;
        let mut mac =
            Hmac::<Sha256>::new_from_slice(key.as_slice()).map_err(|_| Rejection::Malformed)?;
        let body = hex(&Sha256::digest(request.body));
        mac.update(
            format!(
                "{CONTEXT}\n{}\n{}\n{issued_at}\n{request_id}\n{version}\n{body}",
                request.method, request.target
            )
            .as_bytes(),
        );
        Ok(mac)
    }
}

fn well_formed(request: Request<'_>) -> bool {
    !request.method.is_empty()
        && request.method.bytes().all(|byte| byte.is_ascii_uppercase())
        && request.target.starts_with('/')
        && request.target.bytes().all(|byte| byte.is_ascii_graphic())
}

fn is_request_id(value: &str) -> bool {
    value.len() == 36
        && value.bytes().enumerate().all(|(index, byte)| match index {
            8 | 13 | 18 | 23 => byte == b'-',
            _ => byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte),
        })
}

fn decimal(value: &str, max: usize) -> Option<u64> {
    if value.is_empty()
        || value.len() > max
        || !value.bytes().all(|byte| byte.is_ascii_digit())
        || (value.len() > 1 && value.starts_with('0'))
    {
        return None;
    }
    value.parse().ok()
}

fn issued(value: &str) -> Option<i64> {
    let (negative, digits) = match value.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, value),
    };
    let magnitude = i64::try_from(decimal(digits, 18)?).ok()?;
    Some(if negative { -magnitude } else { magnitude })
}

fn hex(bytes: &[u8]) -> String {
    let mut text = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        let _ = write!(text, "{byte:02x}");
    }
    text
}

fn unhex(value: &str) -> Option<[u8; 32]> {
    if value.len() != 64 {
        return None;
    }
    let mut bytes = [0; 32];
    for (index, pair) in value.as_bytes().chunks(2).enumerate() {
        let digit = |byte: u8| match byte {
            b'0'..=b'9' => Some(byte - b'0'),
            b'a'..=b'f' => Some(byte - b'a' + 10),
            _ => None,
        };
        bytes[index] = digit(pair[0])? << 4 | digit(pair[1])?;
    }
    Some(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: &str = "0a1b2c3d-4e5f-4a6b-8c7d-9e0f1a2b3c4d";
    const NOW: i64 = 1_800_000_000;

    fn key(byte: u8) -> String {
        URL_SAFE_NO_PAD.encode([byte; 32])
    }

    fn keys(current: u32, versions: &[(u32, u8)]) -> OpsKeys {
        let entries: Vec<String> = versions
            .iter()
            .map(|(version, byte)| format!(r#"{{"version":{version},"key":"{}"}}"#, key(*byte)))
            .collect();
        OpsKeys::parse(&format!(
            r#"{{"current":{current},"keys":[{}]}}"#,
            entries.join(",")
        ))
        .unwrap()
    }

    fn request(target: &str) -> Request<'_> {
        Request {
            method: "GET",
            target,
            body: b"",
        }
    }

    fn presented(signed: &Signed) -> Presented<'_> {
        Presented {
            key: Some(&signed.key),
            issued_at: Some(&signed.issued_at),
            request_id: Some(&signed.request_id),
            signature: Some(&signed.signature),
        }
    }

    #[test]
    fn a_signed_request_verifies_and_any_change_to_it_does_not() {
        let keys = keys(1, &[(1, 7)]);
        let signed = keys
            .sign(request("/ops/v1/rooms?cursor=a"), NOW, ID)
            .unwrap();
        assert_eq!(signed.signature.len(), 64);
        assert_eq!(
            keys.verify(request("/ops/v1/rooms?cursor=a"), presented(&signed), NOW),
            Ok(())
        );
        let changed = [
            Request {
                method: "POST",
                ..request("/ops/v1/rooms?cursor=a")
            },
            request("/ops/v1/rooms?cursor=b"),
            Request {
                body: b"{}",
                ..request("/ops/v1/rooms?cursor=a")
            },
        ];
        for other in changed {
            assert_eq!(
                keys.verify(other, presented(&signed), NOW),
                Err(Rejection::Mismatch)
            );
        }
        let other_id = "0a1b2c3d-4e5f-4a6b-8c7d-9e0f1a2b3c4e";
        let later = (NOW + 1).to_string();
        for header in [
            Presented {
                request_id: Some(other_id),
                ..presented(&signed)
            },
            Presented {
                issued_at: Some(&later),
                ..presented(&signed)
            },
        ] {
            assert_eq!(
                keys.verify(request("/ops/v1/rooms?cursor=a"), header, NOW),
                Err(Rejection::Mismatch)
            );
        }
        let mut flipped = signed.signature.clone().into_bytes();
        flipped[0] = if flipped[0] == b'0' { b'1' } else { b'0' };
        let flipped = String::from_utf8(flipped).unwrap();
        assert_eq!(
            keys.verify(
                request("/ops/v1/rooms?cursor=a"),
                Presented {
                    signature: Some(&flipped),
                    ..presented(&signed)
                },
                NOW
            ),
            Err(Rejection::Mismatch)
        );
    }

    #[test]
    fn a_signature_is_accepted_for_thirty_seconds_either_way() {
        let keys = keys(1, &[(1, 7)]);
        let signed = keys.sign(request("/ops/v1/live"), NOW, ID).unwrap();
        for now in [NOW - 30, NOW, NOW + 30] {
            assert_eq!(
                keys.verify(request("/ops/v1/live"), presented(&signed), now),
                Ok(())
            );
        }
        for now in [NOW - 31, NOW + 31, i64::MIN, i64::MAX] {
            assert_eq!(
                keys.verify(request("/ops/v1/live"), presented(&signed), now),
                Err(Rejection::Expired)
            );
        }
    }

    #[test]
    fn during_a_rotation_both_versions_verify_and_a_removed_one_does_not() {
        let old = keys(1, &[(1, 7)]);
        let rotating = keys(2, &[(1, 7), (2, 9)]);
        let new = keys(2, &[(2, 9)]);
        let by_old = old.sign(request("/ops/v1/live"), NOW, ID).unwrap();
        let by_new = rotating.sign(request("/ops/v1/live"), NOW, ID).unwrap();
        assert_eq!(by_new.key, "2");
        for signed in [&by_old, &by_new] {
            assert_eq!(
                rotating.verify(request("/ops/v1/live"), presented(signed), NOW),
                Ok(())
            );
        }
        assert_eq!(
            new.verify(request("/ops/v1/live"), presented(&by_old), NOW),
            Err(Rejection::UnknownKey)
        );
        assert_eq!(
            old.verify(request("/ops/v1/live"), presented(&by_new), NOW),
            Err(Rejection::UnknownKey)
        );
        // The same version with a different key is not a match.
        let impostor = keys(1, &[(1, 8)]);
        assert_eq!(
            impostor.verify(request("/ops/v1/live"), presented(&by_old), NOW),
            Err(Rejection::Mismatch)
        );
    }

    #[test]
    fn missing_or_odd_headers_are_refused_before_any_key_is_used() {
        let keys = keys(1, &[(1, 7)]);
        let signed = keys.sign(request("/ops/v1/live"), NOW, ID).unwrap();
        let upper = signed.signature.to_uppercase();
        let short = &signed.signature[..62];
        let odd = [
            Presented::default(),
            Presented {
                signature: None,
                ..presented(&signed)
            },
            Presented {
                key: Some("01"),
                ..presented(&signed)
            },
            Presented {
                key: Some("+1"),
                ..presented(&signed)
            },
            Presented {
                issued_at: Some("1.8e9"),
                ..presented(&signed)
            },
            Presented {
                issued_at: Some(""),
                ..presented(&signed)
            },
            Presented {
                request_id: Some("0A1B2C3D-4E5F-4A6B-8C7D-9E0F1A2B3C4D"),
                ..presented(&signed)
            },
            Presented {
                request_id: Some("not-a-request-id"),
                ..presented(&signed)
            },
            Presented {
                signature: Some(&upper),
                ..presented(&signed)
            },
            Presented {
                signature: Some(short),
                ..presented(&signed)
            },
        ];
        for headers in odd {
            assert_eq!(
                keys.verify(request("/ops/v1/live"), headers, NOW),
                Err(Rejection::Malformed),
                "{headers:?}"
            );
        }
        assert_eq!(
            keys.verify(
                request("/ops/v1/live"),
                Presented {
                    key: Some("4294967296"),
                    ..presented(&signed)
                },
                NOW
            ),
            Err(Rejection::UnknownKey)
        );
        for target in ["ops/v1/live", "/ops/v1/live\nx", "/ops/v1/ live", ""] {
            assert_eq!(
                keys.sign(request(target), NOW, ID),
                Err(Rejection::Malformed)
            );
        }
        assert_eq!(
            keys.sign(
                Request {
                    method: "get",
                    ..request("/ops/v1/live")
                },
                NOW,
                ID
            ),
            Err(Rejection::Malformed)
        );
        assert_eq!(
            keys.sign(request("/ops/v1/live"), NOW, "id"),
            Err(Rejection::Malformed)
        );
    }

    #[test]
    fn only_one_or_two_distinct_full_length_keys_are_accepted() {
        let good = key(7);
        let short = URL_SAFE_NO_PAD.encode([7u8; 31]);
        for text in [
            String::new(),
            r#"{"current":1,"keys":[]}"#.into(),
            format!(r#"{{"current":2,"keys":[{{"version":1,"key":"{good}"}}]}}"#),
            format!(r#"{{"current":0,"keys":[{{"version":0,"key":"{good}"}}]}}"#),
            format!(r#"{{"current":1,"keys":[{{"version":1,"key":"{short}"}}]}}"#),
            format!(r#"{{"current":1,"keys":[{{"version":1,"key":"{good}="}}]}}"#),
            format!(
                r#"{{"current":1,"keys":[{{"version":1,"key":"{good}"}},{{"version":1,"key":"{}"}}]}}"#,
                key(8)
            ),
            format!(
                r#"{{"current":1,"keys":[{{"version":1,"key":"{good}"}},{{"version":2,"key":"{good}"}},{{"version":3,"key":"{good}"}}]}}"#
            ),
            format!(r#"{{"current":1,"keys":[{{"version":1,"key":"{good}"}}],"extra":1}}"#),
        ] {
            assert_eq!(OpsKeys::parse(&text).err(), Some(KeyFileError), "{text}");
        }
        let parsed = keys(2, &[(1, 7), (2, 9)]);
        assert_eq!((parsed.current(), parsed.versions()), (2, vec![1, 2]));
        let shown = format!("{parsed:?}");
        assert_eq!(shown, "OpsKeys { current: 2, versions: [1, 2] }");
        assert!(!shown.contains(&key(7)));
    }
}
