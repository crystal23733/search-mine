//! TS46, TS47 and TS55: operator access against real PostgreSQL with the restricted role.
mod support;
use axum::http::header;
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use liar_admin_server::{domain::InvitationCode, ports::OperatorStore};
use serde_json::json;
use sqlx::Row;
use support::*;
use uuid::Uuid;

const SESSION: &str = "__Host-liar_admin";
const FLOW: &str = "__Host-liar_admin_flow";

#[tokio::test]
#[ignore = "requires real PostgreSQL; executed in database CI"]
async fn owner_enrolls_and_signs_in_with_a_strict_host_cookie() {
    let harness = Harness::new().await;
    let mut owner = harness.owner().await;
    let first = owner.get("/api/session").await.ok();
    assert_eq!(
        (&first["role"], &first["environment"]),
        (&json!("owner"), &json!("staging"))
    );
    assert_eq!(first["idle_expires_at"], json!(START + 1800));
    assert_eq!(first["absolute_expires_at"], json!(START + 43_200));
    assert_eq!(
        first["reauth_until"],
        json!(null),
        "enrolling is not a recent assertion"
    );
    owner.post("/api/auth/logout", json!({})).await.ok();
    owner
        .get("/api/session")
        .await
        .error(401, "unauthenticated");

    let reply = owner.sign_in("owner-subject").await;
    let cookie = reply.cookie(SESSION).unwrap().to_string();
    for part in [
        "; Path=/",
        "; HttpOnly",
        "; Secure",
        "; SameSite=Strict",
        "; Max-Age=43200",
    ] {
        assert!(cookie.contains(part), "{cookie}");
    }
    assert!(!cookie.contains("Domain"));
    assert!(reply.cookie(FLOW).unwrap().contains("Max-Age=0"));
    assert_eq!(reply.headers[header::CACHE_CONTROL], "no-store");
    let second = owner.get("/api/session").await.ok();
    assert_eq!(second["operator_id"], first["operator_id"]);
    assert_eq!(
        second["reauth_until"],
        json!(null),
        "signing in is not a reauthentication"
    );

    // Neither the token nor the provider subject is stored in readable form.
    let token = &owner.cookies[SESSION];
    let stored: Vec<u8> = sqlx::query_scalar(
        "SELECT token_hash FROM ops_admin.operator_sessions WHERE revoked_at IS NULL",
    )
    .fetch_one(&harness.root)
    .await
    .unwrap();
    assert_ne!(stored, token.as_bytes());
    let actions: Vec<_> = harness.audit().await.into_iter().map(|row| row.0).collect();
    assert_eq!(
        actions,
        ["operator.enrolled", "login.ended", "login.succeeded"]
    );
    assert_eq!(harness.count("operator_auth_transactions").await, 0);
    harness.close().await;
}

#[tokio::test]
#[ignore = "requires real PostgreSQL; executed in database CI"]
async fn strangers_and_disabled_operators_are_refused_alike_without_recording_identity() {
    let harness = Harness::new().await;
    let mut owner = harness.owner().await;
    let mut viewer = harness.member(&mut owner, "viewer").await;
    let viewer_subject = "disabled-subject";
    // Give the member a known subject by enrolling another one.
    owner.reauthenticate().await;
    let invitation = owner
        .post("/api/operators/invitations", json!({"role": "viewer"}))
        .await
        .ok();
    let mut disabled = harness.browser();
    let session = disabled
        .enroll(
            invitation["code"].as_str().unwrap(),
            viewer_subject,
            "퇴사자",
        )
        .await;
    let path = format!(
        "/api/operators/{}/disable",
        session["operator_id"].as_str().unwrap()
    );
    owner.post(&path, json!({"revision": 1})).await.ok();
    disabled
        .get("/api/session")
        .await
        .error(401, "unauthenticated");
    viewer.get("/api/session").await.ok();

    let stranger = harness.browser().sign_in("stranger-subject").await;
    let refused = disabled.sign_in(viewer_subject).await;
    assert_eq!(stranger.status, refused.status);
    assert_eq!(stranger.location(), refused.location());
    assert_eq!(stranger.location(), format!("{ORIGIN}/login?result=denied"));
    assert!(refused.cookie(SESSION).is_none());

    let denied: Vec<_> = harness
        .audit()
        .await
        .into_iter()
        .filter(|row| row.0 == "login.denied")
        .collect();
    assert_eq!(denied.len(), 2);
    assert_eq!(denied[0].3, None, "a stranger is not identified");
    assert_eq!(
        denied[1].3.unwrap().to_string(),
        session["operator_id"].as_str().unwrap()
    );
    let rows: Vec<String> =
        sqlx::query_scalar("SELECT e::text FROM ops_admin.operator_audit_events e")
            .fetch_all(&harness.root)
            .await
            .unwrap();
    let digest: String = sqlx::query_scalar(
        "SELECT encode(subject_digest,'hex') FROM ops_admin.operator_identities LIMIT 1",
    )
    .fetch_one(&harness.root)
    .await
    .unwrap();
    for row in rows {
        assert!(!row.contains("subject") && !row.contains(&digest), "{row}");
    }
    harness.close().await;
}

#[tokio::test]
#[ignore = "requires real PostgreSQL; executed in database CI"]
async fn a_verified_google_account_without_the_registered_passkey_gets_no_session() {
    let harness = Harness::new().await;
    let mut owner = harness.owner().await;
    let mut thief = harness.browser();
    let started = thief.post("/api/auth/login/start", json!({})).await.ok();
    thief.provider(&started, "owner-subject").await;
    // A different authenticator answers for the owner's credential.
    let options = thief
        .post("/api/auth/passkey/assert/options", json!({}))
        .await
        .ok();
    let mut credential = owner.assert(&options);
    let mut signature = credential["response"]["signature"]
        .as_str()
        .unwrap()
        .to_string();
    signature.replace_range(
        20..24,
        if &signature[20..24] == "AAAA" {
            "BBBB"
        } else {
            "AAAA"
        },
    );
    credential["response"]["signature"] = json!(signature);
    let reply = thief
        .post(
            "/api/auth/passkey/assert",
            json!({"credential": credential}),
        )
        .await;
    reply.error(403, "passkey_rejected");
    assert!(reply.cookie(SESSION).is_none());
    thief
        .get("/api/session")
        .await
        .error(401, "unauthenticated");
    // The challenge was used up, so the genuine response cannot follow it.
    let genuine = owner.assert(&options);
    thief
        .post("/api/auth/passkey/assert", json!({"credential": genuine}))
        .await
        .error(403, "passkey_rejected");
    let last = harness.audit().await.pop().unwrap();
    assert_eq!(
        (last.0.as_str(), last.2.as_deref()),
        ("login.denied", Some("passkey_rejected"))
    );
    harness.close().await;
}

#[tokio::test]
#[ignore = "requires real PostgreSQL; executed in database CI"]
async fn callbacks_work_once_in_the_browser_that_started_them_for_five_minutes() {
    let harness = Harness::new().await;
    let mut owner = harness.owner().await;
    let expired = format!("{ORIGIN}/login?result=expired");
    let started = owner.post("/api/auth/login/start", json!({})).await.ok();
    let flow = owner.cookies[FLOW].clone();
    let mut other = harness.browser();
    assert_eq!(
        other.provider(&started, "owner-subject").await.location(),
        expired,
        "no flow cookie"
    );
    other.post("/api/auth/login/start", json!({})).await.ok();
    assert_eq!(
        other.provider(&started, "owner-subject").await.location(),
        expired,
        "another browser"
    );
    assert!(
        owner
            .provider(&started, "owner-subject")
            .await
            .location()
            .ends_with("result=passkey")
    );
    owner.cookies.insert(FLOW.into(), flow);
    assert_eq!(
        owner.provider(&started, "owner-subject").await.location(),
        expired,
        "replayed state"
    );

    let mut late = harness.browser();
    let started = late.post("/api/auth/login/start", json!({})).await.ok();
    harness.clock.advance(300);
    assert_eq!(
        late.provider(&started, "owner-subject").await.location(),
        expired
    );

    let mut waiting = harness.browser();
    let started = waiting.post("/api/auth/login/start", json!({})).await.ok();
    waiting.provider(&started, "owner-subject").await;
    let options = waiting
        .post("/api/auth/passkey/assert/options", json!({}))
        .await
        .ok();
    let credential = owner.assert(&options);
    harness.clock.advance(300);
    waiting
        .post(
            "/api/auth/passkey/assert",
            json!({"credential": credential}),
        )
        .await
        .error(403, "passkey_rejected");

    let mut cancelled = harness.browser();
    let started = cancelled
        .post("/api/auth/login/start", json!({}))
        .await
        .ok();
    let state = callback(&started, "x")
        .split("state=")
        .nth(1)
        .unwrap()
        .to_string();
    let reply = cancelled
        .get(&format!(
            "/api/auth/google/callback?error=access_denied&state={state}"
        ))
        .await;
    assert!(reply.location().ends_with("result=cancelled"));
    let mut offline = harness.browser();
    let started = offline.post("/api/auth/login/start", json!({})).await.ok();
    assert!(
        offline
            .provider(&started, "provider-offline")
            .await
            .location()
            .ends_with("result=unavailable")
    );
    let mut forged = harness.browser();
    let started = forged.post("/api/auth/login/start", json!({})).await.ok();
    let path =
        callback(&started, "owner-subject").replace("owner-subject%7C", "owner-subject%7Cwrong");
    assert!(
        forged
            .get(&path)
            .await
            .location()
            .ends_with("result=denied")
    );
    harness.close().await;
}

#[tokio::test]
#[ignore = "requires real PostgreSQL; executed in database CI"]
async fn requests_need_the_operator_origin_and_header() {
    let harness = Harness::new().await;
    let mut owner = harness.owner().await;
    let path = "/api/auth/logout";
    let body = || Some(json!({}));
    owner
        .send("POST", path, body(), |h| {
            h.insert(header::ORIGIN, "https://game.example.test".parse().unwrap());
        })
        .await
        .error(403, "forbidden");
    owner
        .send("POST", path, body(), |h| {
            h.remove(header::ORIGIN);
        })
        .await
        .error(403, "forbidden");
    owner
        .send("POST", path, body(), |h| {
            h.append(header::ORIGIN, "https://game.example.test".parse().unwrap());
        })
        .await
        .error(403, "forbidden");
    owner
        .send("POST", path, body(), |h| {
            h.remove("x-liar-admin");
        })
        .await
        .error(403, "forbidden");
    owner
        .send("GET", "/api/session", None, |h| {
            h.remove("x-liar-admin");
        })
        .await
        .error(403, "forbidden");
    owner
        .send("GET", "/api/session", None, |h| {
            h.insert(header::ORIGIN, "null".parse().unwrap());
        })
        .await
        .error(403, "forbidden");
    owner.get("/api/session").await.ok();
    let denied = harness
        .audit()
        .await
        .into_iter()
        .filter(|row| row.2.as_deref() == Some("origin_rejected"))
        .count();
    assert_eq!(denied, 6);

    // Duplicate cookies are ambiguous, so even a valid token is refused.
    let pair = format!("{SESSION}={0}; {SESSION}={0}", owner.cookies[SESSION]);
    owner
        .send("GET", "/api/session", None, |h| {
            h.insert(header::COOKIE, pair.parse().unwrap());
        })
        .await
        .error(401, "unauthenticated");
    assert_eq!(owner.get("/api/nothing").await.status, 404);

    // A game session cookie means nothing here, even with the same token value.
    let token = owner.cookies.remove(SESSION).unwrap();
    owner.cookies.insert("__Host-liar_session".into(), token);
    owner
        .get("/api/session")
        .await
        .error(401, "unauthenticated");
    harness.close().await;
}

#[tokio::test]
#[ignore = "requires real PostgreSQL; executed in database CI"]
async fn sessions_expire_when_unattended_even_if_the_page_keeps_refreshing() {
    let harness = Harness::new().await;
    let mut owner = harness.owner().await;
    harness.clock.advance(1000);
    let extended = owner.get("/api/session").await.ok();
    assert_eq!(extended["idle_expires_at"], json!(START + 2800));
    for _ in 0..17 {
        harness.clock.advance(100);
        assert_eq!(
            owner.refresh("/api/session").await.ok()["idle_expires_at"],
            json!(START + 2800)
        );
    }
    harness.clock.advance(100);
    owner
        .refresh("/api/session")
        .await
        .error(401, "unauthenticated");

    owner.sign_in("owner-subject").await.ok();
    let started = harness.clock.as_ref();
    for _ in 0..24 {
        started.advance(1799);
        if owner.get("/api/session").await.status == 401 {
            break;
        }
    }
    started.advance(43_200 - 24 * 1799);
    owner
        .get("/api/session")
        .await
        .error(401, "unauthenticated");
    harness.close().await;
}

#[tokio::test]
#[ignore = "requires real PostgreSQL; executed in database CI"]
async fn sign_in_attempts_are_limited_per_source_and_the_refusal_is_audited_once() {
    let harness = Harness::new().await;
    let mut browser = harness.browser();
    for _ in 0..9 {
        browser.post("/api/auth/login/start", json!({})).await.ok();
    }
    browser
        .post(
            "/api/auth/invitations/redeem",
            json!({"code": "ABCDE-ABCDE-ABCDE-ABCDE"}),
        )
        .await
        .error(400, "invitation_invalid");
    for _ in 0..3 {
        browser
            .post("/api/auth/login/start", json!({}))
            .await
            .error(429, "rate_limited");
    }
    harness
        .browser()
        .post("/api/auth/login/start", json!({}))
        .await
        .ok();
    harness.clock.advance(600);
    browser.post("/api/auth/login/start", json!({})).await.ok();
    let audits = harness.audit().await;
    assert_eq!(audits.len(), 1);
    assert_eq!(audits[0].2.as_deref(), Some("rate_limited"));
    // Expired flows are cleared as new ones start.
    assert_eq!(harness.count("operator_auth_transactions").await, 1);
    harness.close().await;
}

#[tokio::test]
#[ignore = "requires real PostgreSQL; executed in database CI"]
async fn bootstrap_invitations_exist_only_while_there_is_no_active_owner() {
    let harness = Harness::new().await;
    let stale = harness.bootstrap_code().await;
    let expired = harness.bootstrap_code().await;
    harness
        .browser()
        .post("/api/auth/invitations/redeem", json!({"code": stale}))
        .await
        .error(400, "invitation_invalid");
    harness.clock.advance(1800);
    harness
        .browser()
        .post("/api/auth/invitations/redeem", json!({"code": expired}))
        .await
        .error(400, "invitation_invalid");

    let code = harness.bootstrap_code().await;
    let mut owner = harness.browser();
    owner.enroll(&code, "owner-subject", "첫 관리자").await;
    harness
        .browser()
        .post("/api/auth/invitations/redeem", json!({"code": code}))
        .await
        .error(400, "invitation_invalid");
    let another = InvitationCode::generate().unwrap();
    assert!(
        harness
            .store
            .bootstrap(another.hash(), START + 1800)
            .await
            .is_err()
    );
    harness.close().await;
}

#[tokio::test]
#[ignore = "requires real PostgreSQL; executed in database CI"]
async fn invitations_enroll_one_person_once_and_die_with_their_issuer() {
    let harness = Harness::new().await;
    let mut owner = harness.owner().await;
    owner.reauthenticate().await;
    let invite = json!({"role": "owner"});
    let code = owner
        .post("/api/operators/invitations", invite.clone())
        .await
        .ok()["code"]
        .as_str()
        .unwrap()
        .to_string();

    // The same Google account cannot become a second operator.
    let mut repeat = harness.browser();
    let started = repeat
        .post("/api/auth/invitations/redeem", json!({"code": code}))
        .await
        .ok();
    assert!(
        repeat
            .provider(&started, "owner-subject")
            .await
            .location()
            .ends_with("result=denied")
    );

    // Two people race for one code; the slower one is refused at the last step.
    let (mut fast, mut slow) = (harness.browser(), harness.browser());
    let first = fast
        .post("/api/auth/invitations/redeem", json!({"code": code}))
        .await
        .ok();
    let second = slow
        .post("/api/auth/invitations/redeem", json!({"code": code}))
        .await
        .ok();
    fast.provider(&first, "fast-subject").await;
    slow.provider(&second, "slow-subject").await;
    assert_eq!(fast.finish_enrollment("빠른 사람").await.status, 204);
    slow.finish_enrollment("느린 사람")
        .await
        .error(400, "invitation_invalid");
    assert_eq!(harness.count("operators").await, 2);

    // A disabled owner's outstanding invitation stops working.
    fast.reauthenticate().await;
    let orphan = fast
        .post("/api/operators/invitations", invite.clone())
        .await
        .ok()["code"]
        .as_str()
        .unwrap()
        .to_string();
    let id = fast.get("/api/session").await.ok()["operator_id"]
        .as_str()
        .unwrap()
        .to_string();
    let mut early = harness.browser();
    let started = early
        .post("/api/auth/invitations/redeem", json!({"code": orphan}))
        .await
        .ok();
    early.provider(&started, "early-subject").await;
    owner
        .post(
            &format!("/api/operators/{id}/disable"),
            json!({"revision": 1}),
        )
        .await
        .ok();
    early
        .finish_enrollment("늦은 등록")
        .await
        .error(400, "invitation_invalid");
    harness
        .browser()
        .post("/api/auth/invitations/redeem", json!({"code": orphan}))
        .await
        .error(400, "invitation_invalid");

    let late = owner.post("/api/operators/invitations", invite).await.ok();
    harness.clock.advance(86_400);
    harness
        .browser()
        .post(
            "/api/auth/invitations/redeem",
            json!({"code": late["code"]}),
        )
        .await
        .error(400, "invitation_invalid");
    harness.close().await;
}

#[tokio::test]
#[ignore = "requires real PostgreSQL; executed in database CI"]
async fn a_disabled_operator_returns_through_a_new_invitation_with_a_new_passkey_only() {
    let harness = Harness::new().await;
    let mut owner = harness.owner().await;
    let subject = "returning-subject";
    owner.reauthenticate().await;
    let first = owner
        .post("/api/operators/invitations", json!({"role": "viewer"}))
        .await
        .ok();
    let mut old_device = harness.browser();
    let id = old_device
        .enroll(first["code"].as_str().unwrap(), subject, "예전 이름")
        .await["operator_id"]
        .as_str()
        .unwrap()
        .to_string();
    let operator: Uuid = id.parse().unwrap();
    let old_passkey: Vec<u8> = sqlx::query_scalar(
        "SELECT credential_id FROM ops_admin.operator_passkeys WHERE operator_id=$1",
    )
    .bind(operator)
    .fetch_one(&harness.root)
    .await
    .unwrap();
    owner
        .post(
            &format!("/api/operators/{id}/disable"),
            json!({"revision": 1}),
        )
        .await
        .ok();
    // Signing in without an invitation stays refused like a stranger.
    assert!(
        old_device
            .sign_in(subject)
            .await
            .location()
            .ends_with("result=denied")
    );

    // Two invitations reach the passkey step while the operator is still disabled.
    harness.clock.advance(1);
    owner.reauthenticate().await;
    let back = owner
        .post("/api/operators/invitations", json!({"role": "moderator"}))
        .await
        .ok();
    let late = owner
        .post("/api/operators/invitations", json!({"role": "owner"}))
        .await
        .ok();
    let (mut new_device, mut other_device) = (harness.browser(), harness.browser());
    for (browser, invitation) in [(&mut new_device, &back), (&mut other_device, &late)] {
        let started = browser
            .post(
                "/api/auth/invitations/redeem",
                json!({"code": invitation["code"]}),
            )
            .await
            .ok();
        assert_eq!(
            browser.provider(&started, subject).await.location(),
            format!("{ORIGIN}/login?result=enroll")
        );
    }
    // The new authenticator files the passkey under the operator id they always had.
    let options = new_device
        .post(
            "/api/auth/passkey/register/options",
            json!({"display_name": "돌아온 사람"}),
        )
        .await
        .ok();
    assert_eq!(
        options["options"]["publicKey"]["user"]["id"],
        json!(URL_SAFE_NO_PAD.encode(operator.as_bytes()))
    );
    assert_eq!(
        new_device.finish_enrollment("돌아온 사람").await.status,
        204
    );
    // The other one finds the operator active again and changes nothing.
    other_device
        .finish_enrollment("두 번째")
        .await
        .error(400, "invitation_invalid");

    let session = new_device.get("/api/session").await.ok();
    assert_eq!(
        session["operator_id"],
        json!(id),
        "the same operator record"
    );
    assert_eq!(session["role"], json!("moderator"));
    assert_eq!(session["display_name"], json!("돌아온 사람"));
    assert_eq!(harness.count("operators").await, 2);
    let passkeys: Vec<Vec<u8>> = sqlx::query_scalar(
        "SELECT credential_id FROM ops_admin.operator_passkeys WHERE operator_id=$1",
    )
    .bind(operator)
    .fetch_all(&harness.root)
    .await
    .unwrap();
    assert_eq!(passkeys.len(), 1);
    assert_ne!(
        passkeys[0], old_passkey,
        "the lost device's passkey is gone"
    );
    let consumed: Vec<bool> = sqlx::query_scalar(
        "SELECT consumed_at IS NOT NULL FROM ops_admin.operator_invitations WHERE role IN ('moderator','owner') AND created_by IS NOT NULL ORDER BY created_at, role",
    )
    .fetch_all(&harness.root)
    .await
    .unwrap();
    assert_eq!(consumed.iter().filter(|used| **used).count(), 1);

    let row = owner
        .get("/api/operators")
        .await
        .ok()
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["id"] == json!(id))
        .unwrap()
        .clone();
    assert_eq!(
        (
            &row["status"],
            &row["role"],
            &row["revision"],
            &row["disabled_at"]
        ),
        (
            &json!("active"),
            &json!("moderator"),
            &json!(3),
            &json!(null)
        )
    );
    let audit = harness.audit().await;
    let returned: Vec<_> = audit
        .iter()
        .filter(|row| row.0 == "operator.reactivated")
        .collect();
    assert_eq!(returned.len(), 1);
    assert_eq!(
        (returned[0].1.as_str(), returned[0].3),
        ("succeeded", Some(operator))
    );
    assert_eq!(
        audit
            .iter()
            .filter(|row| row.0 == "operator.enrolled")
            .count(),
        2,
        "the owner and the first enrollment only"
    );

    // Back and active, the same account is again refused a second record.
    harness.clock.advance(1);
    owner.reauthenticate().await;
    let again = owner
        .post("/api/operators/invitations", json!({"role": "viewer"}))
        .await
        .ok();
    let mut repeat = harness.browser();
    let started = repeat
        .post(
            "/api/auth/invitations/redeem",
            json!({"code": again["code"]}),
        )
        .await
        .ok();
    assert!(
        repeat
            .provider(&started, subject)
            .await
            .location()
            .ends_with("result=denied")
    );
    harness.close().await;
}

#[tokio::test]
#[ignore = "requires real PostgreSQL; executed in database CI"]
async fn only_passkey_steps_may_name_an_operator_and_only_sign_in_must() {
    let harness = Harness::new().await;
    let owner = harness.owner().await;
    drop(owner);
    let operator: Uuid = sqlx::query_scalar("SELECT id FROM ops_admin.operators LIMIT 1")
        .fetch_one(&harness.root)
        .await
        .unwrap();
    let invitation: Uuid =
        sqlx::query_scalar("SELECT id FROM ops_admin.operator_invitations LIMIT 1")
            .fetch_one(&harness.root)
            .await
            .unwrap();
    let insert = |stage: &'static str, named: Option<Uuid>| {
        let root = harness.root.clone();
        async move {
            let digest = (stage != "oauth" && stage != "verifying").then(|| vec![7_u8; 32]);
            sqlx::query("INSERT INTO ops_admin.operator_auth_transactions(id,browser_hash,state_hash,stage,invitation_id,operator_id,subject_digest,digest_key_version,expires_at) VALUES($1,$2,$3,$4,$5,$6,$7,$8,4102444800)")
                .bind(Uuid::new_v4())
                .bind(Uuid::new_v4().as_bytes().repeat(2))
                .bind((stage == "oauth").then(|| Uuid::new_v4().as_bytes().repeat(2)))
                .bind(stage)
                .bind(invitation)
                .bind(named)
                .bind(digest.clone())
                .bind(digest.map(|_| 1_i32))
                .execute(&root)
                .await
                .is_ok()
        }
    };
    assert!(insert("passkey_register", None).await, "a new operator");
    assert!(
        insert("passkey_register", Some(operator)).await,
        "a returning one"
    );
    assert!(insert("passkey_assert", Some(operator)).await);
    assert!(!insert("passkey_assert", None).await);
    assert!(!insert("oauth", Some(operator)).await);
    assert!(!insert("verifying", Some(operator)).await);
    assert!(insert("oauth", None).await);
    harness.close().await;
}

#[tokio::test]
#[ignore = "requires real PostgreSQL; executed in database CI"]
async fn every_endpoint_follows_the_role_matrix() {
    let harness = Harness::new().await;
    let mut owner = harness.owner().await;
    let mut viewer = harness.member(&mut owner, "viewer").await;
    let mut moderator = harness.member(&mut owner, "moderator").await;
    for browser in [&mut viewer, &mut moderator, &mut owner] {
        browser.reauthenticate().await;
    }
    let nobody = Uuid::new_v4();
    // (method, path, body, viewer, moderator, owner)
    let cases = [
        ("GET", "/api/session".into(), None, [200, 200, 200]),
        ("GET", "/api/me/passkeys".into(), None, [200, 200, 200]),
        ("GET", "/api/me/sessions".into(), None, [200, 200, 200]),
        (
            "POST",
            "/api/me/passkeys/options".into(),
            Some(json!({})),
            [200, 200, 200],
        ),
        (
            "DELETE",
            format!("/api/me/passkeys/{nobody}"),
            None,
            [404, 404, 404],
        ),
        (
            "DELETE",
            format!("/api/me/sessions/{nobody}"),
            None,
            [404, 404, 404],
        ),
        ("GET", "/api/dashboard".into(), None, [200, 200, 200]),
        ("GET", "/api/jobs".into(), None, [200, 200, 200]),
        ("GET", "/api/live/rooms".into(), None, [423, 423, 423]),
        ("GET", "/api/live/matches".into(), None, [423, 423, 423]),
        // This database never finished a recovery, so player data is closed to every role alike.
        ("GET", "/api/search?q=player".into(), None, [423, 423, 423]),
        (
            "GET",
            format!("/api/accounts/{nobody}"),
            None,
            [423, 423, 423],
        ),
        (
            "GET",
            format!("/api/matches/{nobody}"),
            None,
            [423, 423, 423],
        ),
        ("GET", "/api/dailies".into(), None, [423, 423, 423]),
        (
            "GET",
            "/api/dailies/any/records".into(),
            None,
            [423, 423, 423],
        ),
        ("GET", "/api/audit".into(), None, [403, 200, 200]),
        ("GET", "/api/operators".into(), None, [403, 403, 200]),
        (
            "POST",
            "/api/operators/invitations".into(),
            Some(json!({"role": "viewer"})),
            [403, 403, 200],
        ),
        (
            "POST",
            format!("/api/operators/{nobody}/role"),
            Some(json!({"role": "viewer", "revision": 1})),
            [403, 403, 404],
        ),
        (
            "POST",
            format!("/api/operators/{nobody}/disable"),
            Some(json!({"revision": 1})),
            [403, 403, 404],
        ),
    ];
    let before = harness.audit().await.len();
    let mut refusals = 0;
    for (method, path, body, expected) in cases {
        for (browser, status) in [&mut viewer, &mut moderator, &mut owner]
            .into_iter()
            .zip(expected)
        {
            harness.clock.advance(1);
            let reply = browser.send(method, &path, body.clone(), |_| {}).await;
            assert_eq!(
                reply.status.as_u16(),
                status,
                "{method} {path} {}",
                reply.body
            );
            refusals += usize::from(status == 403);
        }
        assert_eq!(
            harness
                .browser()
                .send(method, &path, body, |_| {})
                .await
                .status,
            401,
            "{method} {path}"
        );
    }
    let denied = harness
        .audit()
        .await
        .into_iter()
        .skip(before)
        .filter(|row| row.2.as_deref() == Some("role_required"))
        .count();
    assert_eq!(denied, refusals, "every refusal is audited");
    harness.close().await;
}

#[tokio::test]
#[ignore = "requires real PostgreSQL; executed in database CI"]
async fn sensitive_changes_need_a_fresh_assertion() {
    let harness = Harness::new().await;
    let mut owner = harness.owner().await;
    let invite = json!({"role": "viewer"});
    owner
        .post("/api/operators/invitations", invite.clone())
        .await
        .error(428, "reauth_required");
    owner
        .post("/api/me/passkeys/options", json!({}))
        .await
        .error(428, "reauth_required");
    owner.reauthenticate().await;
    assert_eq!(
        owner.get("/api/session").await.ok()["reauth_until"],
        json!(START + 300)
    );
    owner
        .post("/api/operators/invitations", invite.clone())
        .await
        .ok();
    harness.clock.advance(360);
    owner
        .post("/api/operators/invitations", invite.clone())
        .await
        .error(428, "reauth_required");
    // One challenge answers one request, and only for the session that asked.
    let options = owner.post("/api/auth/reauth/options", json!({})).await.ok();
    let credential = json!({"credential": owner.assert(&options)});
    owner
        .post("/api/auth/reauth", credential.clone())
        .await
        .ok();
    owner
        .post("/api/auth/reauth", credential)
        .await
        .error(403, "passkey_rejected");
    owner.post("/api/operators/invitations", invite).await.ok();
    harness.close().await;
}

#[tokio::test]
#[ignore = "requires real PostgreSQL; executed in database CI"]
async fn role_changes_revoke_sessions_and_keep_one_owner() {
    let harness = Harness::new().await;
    let mut owner = harness.owner().await;
    let mut other = harness.member(&mut owner, "viewer").await;
    let owner_id = owner.get("/api/session").await.ok()["operator_id"]
        .as_str()
        .unwrap()
        .to_string();
    let other_id = other.get("/api/session").await.ok()["operator_id"]
        .as_str()
        .unwrap()
        .to_string();
    let (own, theirs) = (
        format!("/api/operators/{owner_id}"),
        format!("/api/operators/{other_id}"),
    );
    harness.clock.advance(1);
    owner.reauthenticate().await;
    owner
        .post(
            &format!("{own}/role"),
            json!({"role": "viewer", "revision": 1}),
        )
        .await
        .error(403, "forbidden");
    owner
        .post(&format!("{own}/disable"), json!({"revision": 1}))
        .await
        .error(409, "last_owner");
    owner
        .post(
            &format!("{theirs}/role"),
            json!({"role": "viewer", "revision": 1}),
        )
        .await
        .error(400, "invalid");
    owner
        .post(
            &format!("{theirs}/role"),
            json!({"role": "owner", "revision": 1}),
        )
        .await
        .ok();
    other
        .get("/api/session")
        .await
        .error(401, "unauthenticated");
    owner
        .post(
            &format!("{theirs}/role"),
            json!({"role": "moderator", "revision": 1}),
        )
        .await
        .error(409, "conflict");
    let list = owner.get("/api/operators").await.ok();
    let row = list
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["id"] == json!(other_id))
        .unwrap()
        .clone();
    assert_eq!(
        (&row["role"], &row["revision"], &row["status"]),
        (&json!("owner"), &json!(2), &json!("active"))
    );

    let detail: serde_json::Value = sqlx::query(
        "SELECT detail FROM ops_admin.operator_audit_events WHERE action='operator.role_changed'",
    )
    .fetch_one(&harness.root)
    .await
    .unwrap()
    .get(0);
    assert_eq!(detail, json!({"from": "viewer", "to": "owner"}));
    owner
        .post(&format!("{theirs}/disable"), json!({"revision": 2}))
        .await
        .ok();
    owner
        .post(&format!("{theirs}/disable"), json!({"revision": 3}))
        .await
        .error(409, "conflict");
    harness.close().await;
}

#[tokio::test]
#[ignore = "requires real PostgreSQL; executed in database CI"]
async fn two_owners_demoting_each_other_leave_one_behind() {
    let harness = Harness::new().await;
    let mut a = harness.owner().await;
    let mut b = harness.member(&mut a, "owner").await;
    let id = async |browser: &mut Browser| {
        browser.get("/api/session").await.ok()["operator_id"]
            .as_str()
            .unwrap()
            .to_string()
    };
    let (a_id, b_id) = (id(&mut a).await, id(&mut b).await);
    b.reauthenticate().await;
    let body = json!({"role": "viewer", "revision": 1});
    let (a_path, b_path) = (
        format!("/api/operators/{b_id}/role"),
        format!("/api/operators/{a_id}/role"),
    );
    // Both requests are held at the row they want to change, so both have already been admitted.
    let mut barrier = harness.root.begin().await.unwrap();
    sqlx::query("SELECT 1 FROM ops_admin.operators FOR NO KEY UPDATE")
        .execute(&mut *barrier)
        .await
        .unwrap();
    let release = async {
        loop {
            let waiting: i64 = sqlx::query_scalar("SELECT count(*) FROM pg_stat_activity WHERE datname=current_database() AND wait_event_type='Lock'")
                .fetch_one(&harness.root)
                .await
                .unwrap();
            if waiting == 2 {
                break barrier.commit().await.unwrap();
            }
            tokio::time::sleep(std::time::Duration::from_millis(5)).await;
        }
    };
    let (first, second, ()) = tokio::join!(
        a.post(&a_path, body.clone()),
        b.post(&b_path, body),
        release
    );
    let mut statuses = [first.status.as_u16(), second.status.as_u16()];
    statuses.sort_unstable();
    assert_eq!(statuses[0], 204);
    assert_eq!(statuses[1], 403, "the demoted owner no longer decides");
    let owners: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM ops_admin.operators WHERE role='owner' AND status='active'",
    )
    .fetch_one(&harness.root)
    .await
    .unwrap();
    assert_eq!(owners, 1);
    harness.close().await;
}

#[tokio::test]
#[ignore = "requires real PostgreSQL; executed in database CI"]
async fn operators_keep_between_one_and_five_passkeys() {
    let harness = Harness::new().await;
    let mut owner = harness.owner().await;
    owner.reauthenticate().await;
    let list = owner.get("/api/me/passkeys").await.ok();
    let first = list[0]["id"].as_str().unwrap().to_string();
    owner
        .delete(&format!("/api/me/passkeys/{first}"))
        .await
        .error(409, "conflict");
    for index in 2..=5 {
        let options = owner.post("/api/me/passkeys/options", json!({})).await.ok();
        // Registering on a device that already holds a credential is refused by the device.
        let mut device = harness.browser();
        let credential = device.register(&options);
        harness.clock.advance(1);
        owner
            .post(
                "/api/me/passkeys",
                json!({"label": format!("기기 {index}"), "credential": credential}),
            )
            .await
            .ok();
    }
    owner
        .post("/api/me/passkeys/options", json!({}))
        .await
        .error(409, "limit_reached");
    assert_eq!(
        owner
            .get("/api/me/passkeys")
            .await
            .ok()
            .as_array()
            .unwrap()
            .len(),
        5
    );

    // A removed passkey cannot finish a sign-in that was already waiting for it.
    let mut waiting = harness.browser();
    let started = waiting.post("/api/auth/login/start", json!({})).await.ok();
    waiting.provider(&started, "owner-subject").await;
    let options = waiting
        .post("/api/auth/passkey/assert/options", json!({}))
        .await
        .ok();
    owner
        .delete(&format!("/api/me/passkeys/{first}"))
        .await
        .ok();
    let credential = owner.assert(&options);
    waiting
        .post(
            "/api/auth/passkey/assert",
            json!({"credential": credential}),
        )
        .await
        .error(403, "passkey_rejected");
    harness.close().await;
}

#[tokio::test]
#[ignore = "requires real PostgreSQL; executed in database CI"]
async fn operators_see_and_revoke_only_their_own_sessions() {
    let harness = Harness::new().await;
    let mut owner = harness.owner().await;
    let mut viewer = harness.member(&mut owner, "viewer").await;
    let foreign = viewer.get("/api/me/sessions").await.ok()[0]["id"]
        .as_str()
        .unwrap()
        .to_string();
    owner
        .delete(&format!("/api/me/sessions/{foreign}"))
        .await
        .error(404, "not_found");
    let old = owner.cookies.clone();
    owner.cookies.clear();
    owner.sign_in("owner-subject").await.ok();
    let sessions = owner.get("/api/me/sessions").await.ok();
    let sessions = sessions.as_array().unwrap();
    assert_eq!(sessions.len(), 2);
    assert_eq!(
        sessions
            .iter()
            .filter(|row| row["current"] == json!(true))
            .count(),
        1
    );
    let stale = sessions
        .iter()
        .find(|row| row["current"] == json!(false))
        .unwrap()["id"]
        .as_str()
        .unwrap();
    owner
        .delete(&format!("/api/me/sessions/{stale}"))
        .await
        .ok();
    owner.get("/api/session").await.ok();
    owner.cookies = old;
    owner
        .get("/api/session")
        .await
        .error(401, "unauthenticated");
    harness.close().await;
}

#[tokio::test]
#[ignore = "requires real PostgreSQL; executed in database CI"]
async fn moderators_read_their_own_audit_rows_and_owners_page_through_all() {
    let harness = Harness::new().await;
    let mut owner = harness.owner().await;
    let mut moderator = harness.member(&mut owner, "moderator").await;
    let id = moderator.get("/api/session").await.ok()["operator_id"].clone();
    let owner_id = owner.get("/api/session").await.ok()["operator_id"]
        .as_str()
        .unwrap()
        .to_string();
    let own = moderator
        .get(&format!("/api/audit?operator={owner_id}"))
        .await
        .ok();
    assert!(!own["events"].as_array().unwrap().is_empty());
    assert!(
        own["events"]
            .as_array()
            .unwrap()
            .iter()
            .all(|row| row["operator_id"] == id)
    );

    for _ in 0..60 {
        sqlx::query("INSERT INTO ops_admin.operator_audit_events(id,occurred_at,request_id,action,outcome,reason_code) VALUES($1,$2,$1,'login.denied','denied','not_allowed')")
            .bind(Uuid::now_v7()).bind(START).execute(&harness.root).await.unwrap();
    }
    let total = harness.count("operator_audit_events").await as usize;
    let first = owner.get("/api/audit").await.ok();
    assert_eq!(first["events"].as_array().unwrap().len(), 50);
    let next = first["next_before"].as_str().unwrap();
    let second = owner.get(&format!("/api/audit?before={next}")).await.ok();
    assert_eq!(second["events"].as_array().unwrap().len(), total - 50);
    assert_eq!(second["next_before"], json!(null));
    harness.clock.advance(1);
    let filtered = owner
        .get("/api/audit?action=operator.enrolled&outcome=succeeded")
        .await
        .ok();
    assert_eq!(filtered["events"].as_array().unwrap().len(), 2);
    assert_eq!(filtered["events"][1]["operator_name"], json!("첫 관리자"));
    let empty = owner
        .get(&format!(
            "/api/audit?from={}&until={}",
            START + 1000,
            START + 2000
        ))
        .await
        .ok();
    assert!(empty["events"].as_array().unwrap().is_empty());
    owner
        .get("/api/audit?outcome=maybe")
        .await
        .error(400, "invalid");
    harness.close().await;
}

#[tokio::test]
#[ignore = "requires real PostgreSQL; executed in database CI"]
async fn authenticated_loops_are_limited_and_audited_once() {
    let harness = Harness::new().await;
    let mut owner = harness.owner().await;
    harness.clock.advance(1);
    for _ in 0..5 {
        owner.get("/api/session").await.ok();
    }
    for _ in 0..4 {
        owner.get("/api/session").await.error(429, "rate_limited");
    }
    harness.clock.advance(1);
    for _ in 0..30 {
        owner
            .delete(&format!("/api/me/sessions/{}", Uuid::new_v4()))
            .await
            .error(404, "not_found");
    }
    owner
        .delete(&format!("/api/me/sessions/{}", Uuid::new_v4()))
        .await
        .error(429, "rate_limited");
    // Signing out always works.
    owner.post("/api/auth/logout", json!({})).await.ok();
    let limited = harness
        .audit()
        .await
        .into_iter()
        .filter(|row| row.2.as_deref() == Some("rate_limited"))
        .count();
    assert_eq!(limited, 2);
    harness.close().await;
}

#[tokio::test]
#[ignore = "requires real PostgreSQL; executed in database CI"]
async fn database_roles_cannot_cross_the_boundary() {
    let harness = Harness::new().await;
    let _owner = harness.owner().await;
    for (role, statement) in [
        ("liar_app", "SELECT 1 FROM ops_admin.operators"),
        (
            "liar_app",
            "INSERT INTO ops_admin.operator_audit_events SELECT * FROM ops_admin.operator_audit_events",
        ),
        ("liar_admin_auth", "SELECT 1 FROM public.auth_accounts"),
        ("liar_admin_auth", "DELETE FROM public.auth_sessions"),
        (
            "liar_admin_auth",
            "UPDATE public.auth_accounts SET nickname='x'",
        ),
        (
            "liar_admin_auth",
            "UPDATE ops_admin.operator_audit_events SET outcome='failed'",
        ),
        (
            "liar_admin_auth",
            "DELETE FROM ops_admin.operator_audit_events",
        ),
        (
            "liar_admin_auth",
            "TRUNCATE ops_admin.operator_audit_events",
        ),
        ("liar_admin_auth", "DELETE FROM ops_admin.operators"),
        ("liar_admin_auth", "CREATE TABLE ops_admin.extra(id int)"),
    ] {
        let mut tx = harness.root.begin().await.unwrap();
        sqlx::query(if role == "liar_app" {
            "SET LOCAL ROLE liar_app"
        } else {
            "SET LOCAL ROLE liar_admin_auth"
        })
        .execute(&mut *tx)
        .await
        .unwrap();
        let error = sqlx::query(statement).execute(&mut *tx).await.unwrap_err();
        let code = error
            .as_database_error()
            .and_then(|error| error.code().map(|code| code.to_string()));
        assert_eq!(code.as_deref(), Some("42501"), "{role}: {statement}");
    }
    harness.close().await;
}

#[tokio::test]
#[ignore = "requires real PostgreSQL; executed in database CI"]
async fn health_does_not_need_a_session_and_reports_the_database() {
    let harness = Harness::new().await;
    let mut browser = harness.browser();
    assert_eq!(
        browser
            .send("GET", "/health/live", None, |h| h.clear())
            .await
            .status,
        204
    );
    assert_eq!(
        browser
            .send("GET", "/health/ready", None, |h| h.clear())
            .await
            .status,
        204
    );
    assert_eq!(
        browser.get("/api/entry").await.ok(),
        json!({"environment": "staging"})
    );
    harness.store.close().await;
    assert_eq!(
        browser
            .send("GET", "/health/ready", None, |h| h.clear())
            .await
            .status,
        503
    );
    browser
        .post("/api/auth/login/start", json!({}))
        .await
        .error(503, "unavailable");
    harness.close().await;
}
