use crate::{
    domain::{AdminError, DigestKeys},
    http::AdminConfig,
};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use liar_admin_protocol::Environment;
use liar_ops_protocol::signing::OpsKeys;
use serde::Deserialize;
use std::{fmt, path::Path};
use url::Url;
use zeroize::{Zeroize, Zeroizing};

const MAX_SECRET: u64 = 16 * 1024;

/// Names the setting to fix without repeating its value.
#[derive(Debug, PartialEq, Eq)]
pub struct ConfigError(pub &'static str);
impl fmt::Display for ConfigError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "missing or invalid setting: {}", self.0)
    }
}
impl std::error::Error for ConfigError {}

pub trait Settings {
    fn value(&self, name: &str) -> Option<String>;
    /// Contents of the file that `<name>_FILE` points to; secrets are never read from the
    /// environment itself.
    fn secret(&self, name: &str) -> Option<Zeroizing<String>>;
}

pub struct ProcessSettings;
impl Settings for ProcessSettings {
    fn value(&self, name: &str) -> Option<String> {
        std::env::var(name).ok()
    }
    fn secret(&self, name: &str) -> Option<Zeroizing<String>> {
        read_secret(std::env::var_os(format!("{name}_FILE"))?.as_ref())
    }
}

fn read_secret(path: &Path) -> Option<Zeroizing<String>> {
    let size = std::fs::metadata(path).ok()?.len();
    if size == 0 || size > MAX_SECRET {
        return None;
    }
    let text = Zeroizing::new(std::fs::read_to_string(path).ok()?);
    let value = Zeroizing::new(text.trim_end_matches(['\r', '\n']).to_owned());
    (!value.is_empty()).then_some(value)
}

pub fn database_url(settings: &impl Settings) -> Result<Zeroizing<String>, ConfigError> {
    secret(settings, "LIAR_ADMIN_DATABASE_URL")
}

fn secret(settings: &impl Settings, name: &'static str) -> Result<Zeroizing<String>, ConfigError> {
    settings.secret(name).ok_or(ConfigError(name))
}

pub struct ServerConfig {
    pub bind: String,
    pub origin: Url,
    pub http: AdminConfig,
    pub database_url: Zeroizing<String>,
    /// A second role that can only read the `ops_read` views.
    pub read_database_url: Zeroizing<String>,
    pub digests: DigestKeys,
    pub google_client_id: String,
    pub google_client_secret: Zeroizing<String>,
    /// The game server's private listener and the shared signing keys, or neither.
    pub ops: Option<(Url, OpsKeys)>,
}
impl ServerConfig {
    pub fn load(settings: &impl Settings) -> Result<Self, ConfigError> {
        let (origin, text) = origin(settings).ok_or(ConfigError("LIAR_ADMIN_ORIGIN"))?;
        let environment = match settings.value("LIAR_ADMIN_ENVIRONMENT").as_deref() {
            Some("production") => Environment::Production,
            Some("staging") => Environment::Staging,
            Some("development") => Environment::Development,
            _ => return Err(ConfigError("LIAR_ADMIN_ENVIRONMENT")),
        };
        let digests = settings
            .secret("LIAR_ADMIN_DIGEST_KEYS")
            .and_then(|value| digest_keys(&value).ok())
            .ok_or(ConfigError("LIAR_ADMIN_DIGEST_KEYS"))?;
        let google_client_id = settings
            .value("LIAR_ADMIN_GOOGLE_CLIENT_ID")
            .filter(|id| {
                !id.is_empty() && id.len() <= 512 && id.bytes().all(|b| b.is_ascii_graphic())
            })
            .ok_or(ConfigError("LIAR_ADMIN_GOOGLE_CLIENT_ID"))?;
        Ok(Self {
            bind: settings
                .value("LIAR_ADMIN_BIND")
                .unwrap_or_else(|| "127.0.0.1:3100".into()),
            origin,
            http: AdminConfig {
                origin: text,
                environment,
            },
            database_url: database_url(settings)?,
            read_database_url: secret(settings, "LIAR_ADMIN_READ_DATABASE_URL")?,
            digests,
            google_client_id,
            google_client_secret: secret(settings, "LIAR_ADMIN_GOOGLE_CLIENT_SECRET")?,
            ops: ops(settings)?,
        })
    }
    pub fn callback(&self) -> Result<Url, AdminError> {
        self.origin
            .join("/api/auth/google/callback")
            .map_err(|_| AdminError::Invalid)
    }
}

/// Both or neither; the URL is an origin only, over the internal network.
fn ops(settings: &impl Settings) -> Result<Option<(Url, OpsKeys)>, ConfigError> {
    match (
        settings.value("LIAR_ADMIN_OPS_URL"),
        settings.secret("LIAR_ADMIN_OPS_KEYS"),
    ) {
        (None, None) => Ok(None),
        (Some(value), Some(keys)) => {
            let url = Url::parse(&value)
                .ok()
                .filter(|url| {
                    matches!(url.scheme(), "http" | "https")
                        && url.host().is_some()
                        && url.username().is_empty()
                        && url.password().is_none()
                        && value == url.origin().ascii_serialization()
                })
                .ok_or(ConfigError("LIAR_ADMIN_OPS_URL"))?;
            let keys = OpsKeys::parse(&keys).map_err(|_| ConfigError("LIAR_ADMIN_OPS_KEYS"))?;
            Ok(Some((url, keys)))
        }
        (None, Some(_)) => Err(ConfigError("LIAR_ADMIN_OPS_URL")),
        (Some(_), None) => Err(ConfigError("LIAR_ADMIN_OPS_KEYS")),
    }
}

/// HTTPS on a named host, because `__Host-` cookies and passkeys accept nothing less.
fn origin(settings: &impl Settings) -> Option<(Url, String)> {
    let value = settings.value("LIAR_ADMIN_ORIGIN")?;
    let url = Url::parse(&value).ok()?;
    let text = url.origin().ascii_serialization();
    let named = matches!(url.host(), Some(url::Host::Domain(_)));
    (url.scheme() == "https" && named && value == text).then_some((url, text))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct KeyFile {
    current: i32,
    keys: Vec<KeyEntry>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct KeyEntry {
    version: i32,
    key: Zeroizing<String>,
}

fn digest_keys(value: &str) -> Result<DigestKeys, AdminError> {
    let file: KeyFile = serde_json::from_str(value).map_err(|_| AdminError::Invalid)?;
    let mut keys = Vec::new();
    for entry in &file.keys {
        let mut key = [0; 32];
        let length = URL_SAFE_NO_PAD
            .decode_slice(entry.key.as_bytes(), &mut key)
            .map_err(|_| AdminError::Invalid)?;
        if length != key.len() {
            return Err(AdminError::Invalid);
        }
        keys.push((entry.version, key));
        key.zeroize();
    }
    DigestKeys::new(file.current, keys)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    struct Fake(HashMap<&'static str, String>);
    impl Settings for Fake {
        fn value(&self, name: &str) -> Option<String> {
            self.0.get(name).cloned()
        }
        fn secret(&self, name: &str) -> Option<Zeroizing<String>> {
            self.0.get(name).cloned().map(Zeroizing::new)
        }
    }
    fn complete() -> Fake {
        let key = URL_SAFE_NO_PAD.encode([9; 32]);
        Fake(HashMap::from([
            ("LIAR_ADMIN_ORIGIN", "https://admin.example.test".into()),
            ("LIAR_ADMIN_ENVIRONMENT", "production".into()),
            ("LIAR_ADMIN_DATABASE_URL", "postgres://x".into()),
            ("LIAR_ADMIN_READ_DATABASE_URL", "postgres://y".into()),
            (
                "LIAR_ADMIN_DIGEST_KEYS",
                format!(r#"{{"current":1,"keys":[{{"version":1,"key":"{key}"}}]}}"#),
            ),
            ("LIAR_ADMIN_GOOGLE_CLIENT_ID", "client".into()),
            ("LIAR_ADMIN_GOOGLE_CLIENT_SECRET", "secret".into()),
        ]))
    }

    #[test]
    fn a_complete_configuration_loads_with_a_private_default_address() {
        let config = ServerConfig::load(&complete()).unwrap();
        assert_eq!(config.bind, "127.0.0.1:3100");
        assert_eq!(config.http.origin, "https://admin.example.test");
        assert_eq!(
            config.callback().unwrap().as_str(),
            "https://admin.example.test/api/auth/google/callback"
        );
    }

    #[test]
    fn every_missing_or_unsafe_setting_is_named_without_its_value() {
        for name in complete().0.keys() {
            let mut settings = complete();
            settings.0.remove(name);
            assert_eq!(ServerConfig::load(&settings).err(), Some(ConfigError(name)));
        }
        for (name, value) in [
            ("LIAR_ADMIN_ORIGIN", "http://admin.example.test"),
            ("LIAR_ADMIN_ORIGIN", "https://admin.example.test/"),
            ("LIAR_ADMIN_ORIGIN", "https://100.64.0.1"),
            ("LIAR_ADMIN_ORIGIN", "https://user@admin.example.test"),
            ("LIAR_ADMIN_ENVIRONMENT", "prod"),
            ("LIAR_ADMIN_GOOGLE_CLIENT_ID", "two words"),
            ("LIAR_ADMIN_DIGEST_KEYS", "{}"),
            (
                "LIAR_ADMIN_DIGEST_KEYS",
                r#"{"current":1,"keys":[{"version":1,"key":"AAAA"}]}"#,
            ),
        ] {
            let mut settings = complete();
            settings.0.insert(name, value.into());
            let error = ServerConfig::load(&settings).err().unwrap();
            assert_eq!(error, ConfigError(name), "{value}");
            assert!(!error.to_string().contains(value));
        }
    }

    #[test]
    fn the_game_listener_is_configured_with_both_values_or_neither() {
        assert!(ServerConfig::load(&complete()).unwrap().ops.is_none());
        let keys = format!(
            r#"{{"current":1,"keys":[{{"version":1,"key":"{}"}}]}}"#,
            URL_SAFE_NO_PAD.encode([5; 32])
        );
        let with = |url: &str, keys: &str| {
            let mut settings = complete();
            settings.0.insert("LIAR_ADMIN_OPS_URL", url.into());
            settings.0.insert("LIAR_ADMIN_OPS_KEYS", keys.into());
            settings
        };
        let (url, parsed) = ServerConfig::load(&with("http://ops-listener:3100", &keys))
            .unwrap()
            .ops
            .unwrap();
        assert_eq!(
            (url.as_str(), parsed.current()),
            ("http://ops-listener:3100/", 1)
        );
        for name in ["LIAR_ADMIN_OPS_URL", "LIAR_ADMIN_OPS_KEYS"] {
            let mut settings = with("http://ops-listener:3100", &keys);
            settings.0.remove(name);
            let missing = if name == "LIAR_ADMIN_OPS_URL" {
                "LIAR_ADMIN_OPS_URL"
            } else {
                "LIAR_ADMIN_OPS_KEYS"
            };
            assert_eq!(
                ServerConfig::load(&settings).err(),
                Some(ConfigError(missing))
            );
        }
        for url in [
            "ops-listener:3100",
            "ftp://ops-listener:3100",
            "http://ops-listener:3100/ops",
            "http://ops-listener:3100?x=1",
            "http://user@ops-listener:3100",
        ] {
            assert_eq!(
                ServerConfig::load(&with(url, &keys)).err(),
                Some(ConfigError("LIAR_ADMIN_OPS_URL")),
                "{url}"
            );
        }
        assert_eq!(
            ServerConfig::load(&with("http://ops-listener:3100", "{}")).err(),
            Some(ConfigError("LIAR_ADMIN_OPS_KEYS"))
        );
    }

    #[test]
    fn secrets_come_only_from_bounded_files() {
        let folder = std::env::temp_dir().join(format!("liar-admin-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir(&folder).unwrap();
        let read = |name: &str, content: &str| {
            let path = folder.join(name);
            std::fs::write(&path, content).unwrap();
            read_secret(&path)
        };
        assert_eq!(read("good", "value\n").unwrap().as_str(), "value");
        assert!(read("empty", "").is_none());
        assert!(read("blank", "\n").is_none());
        assert!(read("large", &"x".repeat(MAX_SECRET as usize + 1)).is_none());
        assert!(read_secret(&folder.join("absent")).is_none());
        std::fs::remove_dir_all(folder).unwrap();
    }
}
