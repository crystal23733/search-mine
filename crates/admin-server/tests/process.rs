//! The shipped executables and the crate boundary.
mod support;
use liar_admin_server::ports::Clock;
use serde_json::{Value, json};
use std::{path::PathBuf, process::Stdio, time::Duration};
use support::*;
use tokio::process::Command;
use url::Url;
use uuid::Uuid;

/// An empty environment, so nothing but the listed settings can influence the program.
fn program(path: &str) -> Command {
    let mut command = Command::new(path);
    command.env_clear();
    if let Some(profile) = std::env::var_os("LLVM_PROFILE_FILE") {
        command.env("LLVM_PROFILE_FILE", profile);
    }
    command
}

struct Secrets(PathBuf);
impl Secrets {
    fn new() -> Self {
        let folder = std::env::temp_dir().join(format!("liar-admin-process-{}", Uuid::new_v4()));
        std::fs::create_dir(&folder).unwrap();
        Self(folder)
    }
    fn file(&self, name: &str, value: &str) -> PathBuf {
        let path = self.0.join(name);
        std::fs::write(&path, value).unwrap();
        path
    }
}
impl Drop for Secrets {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn restricted_url(harness: &Harness, role: &str) -> String {
    let mut url = Url::parse(&std::env::var("DATABASE_URL").unwrap()).unwrap();
    url.set_path(harness.database());
    url.query_pairs_mut()
        .append_pair("options", &format!("-crole={role}"));
    url.into()
}

#[tokio::test]
#[ignore = "requires real PostgreSQL; executed in database CI"]
async fn the_host_tool_prints_one_working_code_and_stops_after_the_first_owner() {
    let harness = Harness::new().await;
    let now = liar_admin_server::infra::SystemClock.now();
    harness.clock.advance(now - START);
    let secrets = Secrets::new();
    let url = secrets.file("database", &restricted_url(&harness, "liar_admin_auth"));
    let run = async || {
        program(env!("CARGO_BIN_EXE_bootstrap_owner"))
            .env("LIAR_ADMIN_DATABASE_URL_FILE", &url)
            .output()
            .await
            .unwrap()
    };
    let output = run().await;
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let code = String::from_utf8(output.stdout).unwrap();
    assert_eq!(code.lines().count(), 1);
    let mut owner = harness.browser();
    let session = owner
        .enroll(code.trim(), "owner-subject", "첫 관리자")
        .await;
    assert_eq!(session["role"], json!("owner"));
    let refused = run().await;
    assert!(!refused.status.success());
    assert!(refused.stdout.is_empty());
    assert!(String::from_utf8_lossy(&refused.stderr).contains("active owner already exists"));
    harness.close().await;
}

#[tokio::test]
#[ignore = "requires real PostgreSQL; executed in database CI"]
async fn the_server_starts_from_file_secrets_and_stops_on_sigterm() {
    let harness = Harness::new().await;
    let secrets = Secrets::new();
    let port = std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    let key = "A".repeat(42) + "E";
    let mut server = program(env!("CARGO_BIN_EXE_liar-admin-server"))
        .env("LIAR_ADMIN_BIND", format!("127.0.0.1:{port}"))
        .env("LIAR_ADMIN_ORIGIN", ORIGIN)
        .env("LIAR_ADMIN_ENVIRONMENT", "production")
        .env("LIAR_ADMIN_GOOGLE_CLIENT_ID", "client-1")
        .env(
            "LIAR_ADMIN_DATABASE_URL_FILE",
            secrets.file("database", &restricted_url(&harness, "liar_admin_auth")),
        )
        .env(
            "LIAR_ADMIN_READ_DATABASE_URL_FILE",
            secrets.file("reads", &restricted_url(&harness, "liar_admin_read")),
        )
        .env(
            "LIAR_ADMIN_GOOGLE_CLIENT_SECRET_FILE",
            secrets.file("google", "client-secret"),
        )
        .env(
            "LIAR_ADMIN_DIGEST_KEYS_FILE",
            secrets.file(
                "digests",
                &json!({"current": 1, "keys": [{"version": 1, "key": key}]}).to_string(),
            ),
        )
        .kill_on_drop(true)
        .spawn()
        .unwrap();
    let base = format!("http://127.0.0.1:{port}");
    let client = reqwest::Client::new();
    let mut ready = None;
    for _ in 0..200 {
        if let Ok(response) = client.get(format!("{base}/health/ready")).send().await {
            ready = Some(response.status().as_u16());
            break;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    assert_eq!(ready, Some(204));
    let entry: Value = client
        .get(format!("{base}/api/entry"))
        .header("x-liar-admin", "1")
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(entry, json!({"environment": "production"}));
    let started: Value = client
        .post(format!("{base}/api/auth/login/start"))
        .header("x-liar-admin", "1")
        .header("origin", ORIGIN)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert!(
        started["authorization_url"]
            .as_str()
            .unwrap()
            .starts_with("https://accounts.google.com/")
    );
    let id = server.id().unwrap().to_string();
    assert!(
        Command::new("kill")
            .args(["-TERM", &id])
            .status()
            .await
            .unwrap()
            .success()
    );
    let status = tokio::time::timeout(Duration::from_secs(5), server.wait())
        .await
        .unwrap()
        .unwrap();
    assert!(status.success());
    harness.close().await;
}

#[tokio::test]
async fn a_bad_configuration_stops_both_programs_and_names_the_setting() {
    for (path, setting) in [
        (env!("CARGO_BIN_EXE_liar-admin-server"), "LIAR_ADMIN_ORIGIN"),
        (
            env!("CARGO_BIN_EXE_bootstrap_owner"),
            "LIAR_ADMIN_DATABASE_URL",
        ),
    ] {
        let output = program(path).stdin(Stdio::null()).output().await.unwrap();
        assert!(!output.status.success());
        assert!(String::from_utf8_lossy(&output.stderr).contains(setting));
    }
}

/// TS55: the operator process must not be able to generate boards or judge matches.
#[test]
fn the_operator_service_does_not_link_game_code() {
    let output = std::process::Command::new(env!("CARGO"))
        .args([
            "tree",
            "--locked",
            "--offline",
            "-p",
            "liar-admin-server",
            "-e",
            "normal,build",
            "--prefix",
            "none",
            "--format",
            "{p}",
        ])
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let tree = String::from_utf8(output.stdout).unwrap();
    let mut own: Vec<_> = tree
        .lines()
        .filter_map(|line| line.split(' ').next())
        .filter(|name| name.starts_with("liar-"))
        .collect();
    own.sort_unstable();
    own.dedup();
    assert_eq!(
        own,
        [
            "liar-admin-protocol",
            "liar-admin-server",
            "liar-ops-protocol"
        ]
    );
}
