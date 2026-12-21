use super::*;
use liar_ops_protocol::{Permission, Role};
use uuid::Uuid;

const NOW: i64 = 1_800_000_000;

fn operator(id: u128, role: Role) -> Operator {
    Operator {
        id: Uuid::from_u128(id),
        role,
        active: true,
        revision: 3,
    }
}

#[test]
fn session_ends_at_the_idle_limit_and_never_outlives_twelve_hours() {
    let times = SessionTimes::start(NOW);
    assert!(times.live(NOW + 1799));
    assert!(!times.live(NOW + 1800));
    assert!(
        !times.live(NOW - 1),
        "a clock moving backwards must not revive a session"
    );
    let mut kept = times;
    for step in 1..=24 {
        kept = kept.touch(NOW + step * 1799);
    }
    assert_eq!(kept.absolute_expires_at, NOW + 43_200);
    assert_eq!(kept.idle_expires_at, kept.absolute_expires_at);
    assert!(kept.live(NOW + 43_199));
    assert!(!kept.live(NOW + 43_200));
}

#[test]
fn sensitive_actions_need_a_separate_assertion_within_five_minutes() {
    use Permission::*;
    assert_eq!(
        authorize(Role::Owner, ManageOperators, None, NOW),
        Err(AdminError::ReauthRequired)
    );
    assert_eq!(
        authorize(Role::Owner, ManageOperators, Some(NOW - 299), NOW),
        Ok(())
    );
    assert_eq!(
        authorize(Role::Owner, ManageOperators, Some(NOW - 300), NOW),
        Err(AdminError::ReauthRequired)
    );
    assert_eq!(
        authorize(Role::Owner, ManageOperators, Some(NOW + 1), NOW),
        Err(AdminError::ReauthRequired)
    );
    assert_eq!(
        authorize(Role::Moderator, ManageOperators, Some(NOW), NOW),
        Err(AdminError::Forbidden)
    );
    assert_eq!(authorize(Role::Viewer, ReadOwnAccess, None, NOW), Ok(()));
    assert_eq!(reauth_until(Some(NOW - 10), NOW), Some(NOW + 290));
    assert_eq!(reauth_until(Some(NOW - 300), NOW), None);
}

#[test]
fn role_changes_protect_the_actor_and_the_last_owner() {
    let (a, b, viewer) = (
        operator(1, Role::Owner),
        operator(2, Role::Owner),
        operator(3, Role::Viewer),
    );
    assert_eq!(
        check_role_change(&a, &viewer, Role::Moderator, 3, 2),
        Ok(())
    );
    assert_eq!(check_role_change(&a, &b, Role::Viewer, 3, 2), Ok(()));
    assert_eq!(
        check_role_change(&a, &a, Role::Viewer, 3, 2),
        Err(AdminError::Forbidden)
    );
    assert_eq!(
        check_role_change(&a, &b, Role::Viewer, 3, 1),
        Err(AdminError::LastOwner)
    );
    assert_eq!(
        check_role_change(&a, &viewer, Role::Viewer, 3, 2),
        Err(AdminError::Invalid)
    );
    assert_eq!(
        check_role_change(&a, &viewer, Role::Owner, 2, 2),
        Err(AdminError::Conflict)
    );
    let gone = Operator {
        active: false,
        ..viewer.clone()
    };
    assert_eq!(
        check_role_change(&a, &gone, Role::Owner, 3, 2),
        Err(AdminError::Conflict)
    );
    // The actor may have lost the role while waiting for the row lock.
    let demoted = Operator {
        role: Role::Viewer,
        ..b.clone()
    };
    assert_eq!(
        check_role_change(&demoted, &viewer, Role::Owner, 3, 1),
        Err(AdminError::Forbidden)
    );
    let disabled = Operator {
        active: false,
        ..b.clone()
    };
    assert_eq!(
        check_disable(&disabled, &viewer, 3, 1),
        Err(AdminError::Forbidden)
    );
    assert_eq!(check_disable(&a, &viewer, 3, 1), Ok(()));
    assert_eq!(check_disable(&a, &a, 3, 2), Ok(()));
    assert_eq!(check_disable(&a, &a, 3, 1), Err(AdminError::LastOwner));
    assert_eq!(check_disable(&a, &gone, 3, 2), Err(AdminError::Conflict));
    assert_eq!(check_disable(&a, &viewer, 9, 2), Err(AdminError::Conflict));
}

#[test]
fn invitation_codes_survive_retyping_but_nothing_else() {
    let code = InvitationCode::generate().unwrap();
    let shown = code.expose().to_string();
    assert_eq!(shown.len(), 23);
    assert_eq!(shown.split('-').count(), 4);
    let retyped =
        InvitationCode::parse(&format!(" {} ", shown.to_lowercase().replace('-', " "))).unwrap();
    assert_eq!(retyped.hash(), code.hash());
    assert_ne!(InvitationCode::generate().unwrap().hash(), code.hash());
    for bad in [
        "",
        "ABCDE",
        "ABCDE-ABCDE-ABCDE-ABCD0",
        "ABCDE-ABCDE-ABCDE-ABCDEF",
        "ABCDE-ABCDE-ABCDE-ABCD\u{212a}",
    ] {
        assert_eq!(
            InvitationCode::parse(bad).err(),
            Some(AdminError::InvitationInvalid),
            "{bad}"
        );
    }
    assert!(InvitationCode::parse(&"-".repeat(5000)).is_err());
}

#[test]
fn flow_secret_yields_independent_nonce_and_verifier() {
    let token = SecretToken::generate().unwrap();
    let again = SecretToken::parse(&token.expose()).unwrap();
    assert_eq!(token.hash(), again.hash());
    assert_eq!(
        token.derive("nonce").as_str(),
        again.derive("nonce").as_str()
    );
    assert_ne!(
        token.derive("nonce").as_str(),
        token.derive("pkce").as_str()
    );
    assert_ne!(token.derive("pkce").as_str(), token.expose().as_str());
    assert_eq!(
        token.derive("pkce").len(),
        43,
        "RFC 7636 minimum verifier length"
    );
    assert!(SecretToken::parse("short").is_err());
    assert!(SecretToken::parse(&"*".repeat(43)).is_err());
}

#[test]
fn subject_digests_are_keyed_versioned_and_current_first() {
    let keys = DigestKeys::new(2, vec![(1, [1; 32]), (2, [2; 32])]).unwrap();
    let digests = keys.digest("subject").unwrap();
    assert_eq!(
        digests.iter().map(|d| d.version).collect::<Vec<_>>(),
        [2, 1]
    );
    assert_ne!(digests[0].value, digests[1].value);
    assert_ne!(keys.digest("other").unwrap()[0].value, digests[0].value);
    for bad in ["", "a\nb", &"a".repeat(256)] {
        assert!(keys.digest(bad).is_err());
    }
    for (current, set) in [
        (1, vec![]),
        (3, vec![(1, [1; 32])]),
        (0, vec![(0, [1; 32])]),
        (1, vec![(1, [0; 32])]),
        (1, vec![(1, [1; 32]), (1, [2; 32])]),
    ] {
        assert!(DigestKeys::new(current, set).is_err());
    }
}

#[test]
fn names_are_normalized_and_cannot_hide_characters() {
    assert_eq!(
        display_name("  \u{1112}\u{1161}\u{11ab}별 ").unwrap(),
        "한별"
    );
    assert_eq!(display_name(&"가".repeat(32)).unwrap().chars().count(), 32);
    for bad in [
        "a",
        " a ",
        &"가".repeat(33),
        "ab\ncd",
        "ab\u{202e}cd",
        "ab\u{200b}cd",
        "ab\u{2066}cd",
    ] {
        assert_eq!(display_name(bad), Err(AdminError::Invalid), "{bad:?}");
    }
    assert_eq!(passkey_label("맥").unwrap(), "맥");
    assert!(passkey_label("  ").is_err());
}

#[test]
fn limits_slide_and_report_only_the_first_refusal() {
    let limiter = RateLimiter::new(2, 10);
    assert_eq!(limiter.check("a", NOW), Decision::Allowed);
    assert_eq!(limiter.check("a", NOW + 5), Decision::Allowed);
    assert_eq!(
        limiter.check("a", NOW + 9),
        Decision::Denied { first: true }
    );
    assert_eq!(
        limiter.check("a", NOW + 9),
        Decision::Denied { first: false }
    );
    assert_eq!(limiter.check("b", NOW + 9), Decision::Allowed);
    assert_eq!(
        limiter.check("a", NOW + 10),
        Decision::Allowed,
        "the first entry has left the window"
    );
    assert_eq!(
        limiter.check("a", NOW + 11),
        Decision::Denied { first: true }
    );
}

#[test]
fn limiter_memory_is_bounded_and_fails_closed() {
    let limiter = RateLimiter::new(1, 10);
    for key in 0..RateLimiter::MAX_KEYS {
        assert_eq!(limiter.check(&key.to_string(), NOW), Decision::Allowed);
    }
    assert!(matches!(
        limiter.check("one more", NOW),
        Decision::Denied { .. }
    ));
    assert_eq!(
        limiter.check("one more", NOW + 10),
        Decision::Allowed,
        "expired keys are dropped"
    );
}

#[test]
fn audit_names_fit_the_database_constraint() {
    for action in AuditAction::ALL {
        let name = action.as_str();
        assert!(name.len() <= 64 && name.contains('.'));
        assert!(
            name.bytes()
                .all(|b| b.is_ascii_lowercase() || b == b'_' || b == b'.'),
            "{name}"
        );
    }
}
