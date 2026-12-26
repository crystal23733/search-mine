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
fn flow_secrets_round_trip_and_reject_malformed_values() {
    let token = SecretToken::generate().unwrap();
    let again = SecretToken::parse(&token.expose()).unwrap();
    assert_eq!(token.hash(), again.hash());
    assert_ne!(token.hash(), SecretToken::generate().unwrap().hash());
    assert!(SecretToken::parse("short").is_err());
    assert!(SecretToken::parse(&"*".repeat(43)).is_err());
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

#[test]
fn search_takes_an_identifier_or_a_name_start_of_two_to_sixteen_characters() {
    let id = Uuid::from_u128(7);
    assert_eq!(
        SearchTerm::parse(&format!("  {}\n", id.hyphenated())),
        Ok(SearchTerm::Id(id))
    );
    assert_eq!(
        SearchTerm::parse(" Mi "),
        Ok(SearchTerm::NicknamePrefix("Mi".into()))
    );
    assert_eq!(
        SearchTerm::parse("가나다라마바사아자차카타파하가나"),
        Ok(SearchTerm::NicknamePrefix(
            "가나다라마바사아자차카타파하가나".into()
        ))
    );
    for refused in [
        "",
        "M",
        "가나다라마바사아자차카타파하가나다",
        "Mi\u{200b}na",
        "a\u{0}b",
    ] {
        assert_eq!(
            SearchTerm::parse(refused),
            Err(AdminError::Invalid),
            "{refused:?}"
        );
    }
}

#[test]
fn search_cursor_round_trips_and_refuses_anything_else() {
    let cursor = SearchCursor {
        id: Uuid::from_u128(9),
        nickname_key: "mina kim".into(),
    };
    assert_eq!(SearchCursor::parse(&cursor.encode()), Ok(cursor.clone()));
    let id = cursor.id.hyphenated().to_string();
    for refused in [
        String::new(),
        id.clone(),
        format!("{}x", &id[..35]),
        format!("{id}a\u{0}b"),
        format!("{id}{}", "a".repeat(513)),
        format!("{}mina", id.replace('-', "_")),
    ] {
        assert_eq!(
            SearchCursor::parse(&refused),
            Err(AdminError::Invalid),
            "{refused:?}"
        );
    }
    assert_eq!(
        SearchCursor::parse(&format!("{id}{}", "a".repeat(512))).map(|c| c.nickname_key.len()),
        Ok(512)
    );
}

#[test]
fn deleted_accounts_keep_their_seats_in_order() {
    use liar_admin_protocol::{MatchPlayer, PlayerKind};
    let player = |seat, kind| MatchPlayer {
        seat,
        kind,
        account_id: None,
        nickname: None,
        outcome: None,
        opened_safe: Some(3),
        rank: Some(seat + 1),
        tied: false,
        forfeited: false,
    };
    let seats = fill_seats(
        4,
        vec![player(3, PlayerKind::Bot), player(1, PlayerKind::Account)],
    );
    assert_eq!(
        seats.iter().map(|p| p.seat).collect::<Vec<_>>(),
        [0, 1, 2, 3]
    );
    assert_eq!(
        seats.iter().map(|p| p.kind).collect::<Vec<_>>(),
        [
            PlayerKind::Deleted,
            PlayerKind::Account,
            PlayerKind::Deleted,
            PlayerKind::Bot
        ]
    );
    let deleted = &seats[0];
    assert_eq!(
        (deleted.opened_safe, deleted.rank, deleted.outcome),
        (None, None, None)
    );
    assert_eq!(
        fill_seats(
            2,
            vec![player(0, PlayerKind::Bot), player(1, PlayerKind::Bot)]
        )
        .len(),
        2
    );
}

#[test]
fn every_job_is_listed_and_never_run_differs_from_failed() {
    use liar_admin_protocol::{JobName, JobRunView, RunOutcome};
    let run = |job, outcome, at| JobRunView {
        job,
        step: "step".into(),
        outcome,
        result_code: "complete".into(),
        started_at: at - 1,
        finished_at: at,
    };
    let mut runs: Vec<_> = (0..25)
        .map(|at| run(JobName::Metrics, RunOutcome::Succeeded, 100 + at))
        .collect();
    runs.push(run(JobName::Metrics, RunOutcome::Failed, 50));
    runs.push(run(JobName::Backup, RunOutcome::Failed, 300));
    let jobs = summarize_jobs(runs);
    assert_eq!(
        jobs.iter().map(|status| status.job).collect::<Vec<_>>(),
        JobName::ALL
    );
    let metrics = &jobs[3];
    assert_eq!(metrics.recent.len(), RECENT_RUNS);
    assert_eq!(metrics.recent[0].finished_at, 124, "newest first");
    assert_eq!(
        metrics.last_succeeded.as_ref().map(|r| r.finished_at),
        Some(124)
    );
    assert_eq!(
        metrics.last_failed.as_ref().map(|r| r.finished_at),
        Some(50),
        "an old failure stays visible after newer successes"
    );
    assert_eq!(
        (
            jobs[0].last_succeeded.is_none(),
            jobs[0].last_failed.is_some()
        ),
        (true, true)
    );
    for never in [&jobs[1], &jobs[2]] {
        assert_eq!(
            (
                &never.last_succeeded,
                &never.last_failed,
                never.recent.len()
            ),
            (&None, &None, 0)
        );
    }
}

#[test]
fn live_pages_accept_canonical_ids_and_check_what_the_game_server_sent() {
    use liar_ops_protocol::live::{LiveMatch, LiveMatchKind, LiveMatches};
    use std::collections::HashMap;
    let id = Uuid::from_u128(0x1234_5678_9abc_4def_8123_4567_89ab_cdef);
    assert_eq!(live_cursor(&id.to_string()), Ok(id));
    for text in [
        id.to_string().to_uppercase(),
        id.simple().to_string(),
        Uuid::nil().to_string(),
        String::new(),
    ] {
        assert_eq!(live_cursor(&text), Err(AdminError::Invalid), "{text}");
    }

    let (a, b) = (Uuid::from_u128(1), Uuid::from_u128(2));
    let game = |accounts: Vec<Option<String>>| LiveMatch {
        match_id: id.to_string(),
        kind: LiveMatchKind::Duel,
        elapsed_seconds: 3,
        accounts,
        safe_cells: None,
        seats: vec![],
    };
    let page = LiveMatches {
        matches: vec![
            game(vec![Some(b.to_string()), Some(a.to_string())]),
            game(vec![Some(a.to_string()), None]),
        ],
        next: Some(id.to_string()),
    };
    assert_eq!(live_accounts(&page), Ok(vec![a, b]));
    let view = name_seats(page, &HashMap::from([(a, "Alice".to_owned())])).unwrap();
    assert_eq!(view.next, Some(id.to_string()));
    let names: Vec<_> = view.matches[0]
        .participants
        .iter()
        .map(|seat| (seat.account_id, seat.nickname.as_deref()))
        .collect();
    assert_eq!(names, [(Some(b), None), (Some(a), Some("Alice"))]);
    // A game server from before #278 sends no progress: the seats say so instead of zero.
    assert_eq!(
        view.matches[1].participants[1],
        liar_admin_protocol::LiveParticipant {
            account_id: None,
            nickname: None,
            opened_safe: None,
            connection: None,
        }
    );
    assert_eq!(view.matches[1].safe_cells, None);

    let bad = [
        LiveMatches {
            matches: vec![game(vec![Some("a".into())])],
            next: None,
        },
        LiveMatches {
            matches: vec![game(vec![None; 5])],
            next: None,
        },
        LiveMatches {
            matches: vec![game(vec![]); 51],
            next: None,
        },
    ];
    for page in bad {
        assert_eq!(live_accounts(&page), Err(AdminError::LiveUnavailable));
    }
    for page in [
        LiveMatches {
            matches: vec![LiveMatch {
                match_id: "m".into(),
                ..game(vec![])
            }],
            next: None,
        },
        LiveMatches {
            matches: vec![game(vec![Some("a".into())])],
            next: None,
        },
        LiveMatches {
            matches: vec![],
            next: Some("NEXT".into()),
        },
    ] {
        assert_eq!(
            name_seats(page, &HashMap::new()).err(),
            Some(AdminError::LiveUnavailable)
        );
    }
}

#[test]
fn live_progress_is_passed_on_by_seat_only_when_it_is_consistent() {
    use liar_ops_protocol::live::{
        LiveMatch, LiveMatchKind, LiveMatches, LiveSeat,
        SeatConnection::{Connected, Left, Reconnecting},
    };
    use std::collections::HashMap;
    let id = Uuid::from_u128(0x1234_5678_9abc_4def_8123_4567_89ab_cdef);
    let a = Uuid::from_u128(1);
    let seat = |opened_safe, connection| LiveSeat {
        opened_safe,
        connection,
    };
    let game = |safe_cells, seats| LiveMatches {
        matches: vec![LiveMatch {
            match_id: id.to_string(),
            kind: LiveMatchKind::Race,
            elapsed_seconds: 3,
            accounts: vec![Some(a.to_string()), None, None],
            safe_cells,
            seats,
        }],
        next: None,
    };
    let view = name_seats(
        game(
            Some(381),
            vec![seat(381, Connected), seat(0, Reconnecting), seat(17, Left)],
        ),
        &HashMap::new(),
    )
    .unwrap();
    let found = &view.matches[0];
    assert_eq!(found.safe_cells, Some(381));
    let progress: Vec<_> = found
        .participants
        .iter()
        .map(|seat| (seat.opened_safe, seat.connection))
        .collect();
    assert_eq!(
        progress,
        [
            (Some(381), Some(Connected)),
            (Some(0), Some(Reconnecting)),
            (Some(17), Some(Left)),
        ]
    );
    // Anything that cannot describe these seats makes the whole page unavailable.
    for page in [
        game(Some(381), vec![seat(1, Connected); 2]),
        game(Some(381), vec![seat(1, Connected); 4]),
        game(None, vec![seat(1, Connected); 3]),
        game(
            Some(381),
            vec![seat(1, Connected), seat(382, Connected), seat(1, Left)],
        ),
        game(Some(0), vec![]),
    ] {
        assert_eq!(
            name_seats(page, &HashMap::new()).err(),
            Some(AdminError::LiveUnavailable)
        );
    }
}

mod commands {
    use super::*;
    use liar_admin_protocol::{
        AccountSummary, AuditAction, SanctionKind, SanctionState,
        commands::{ActionReason, CommandResult, OpsCommand, ReversalReason, SanctionDuration},
    };
    use serde_json::json;

    const ACCOUNT: Uuid = Uuid::from_u128(0x7f3a2c91_5d0e_4b8a_9c11_3e6f0a7d2b44);

    fn summary(nickname: Option<&str>) -> AccountSummary {
        AccountSummary {
            id: ACCOUNT,
            nickname: nickname.map(Into::into),
            created_on: "2026-09-03".into(),
            last_seen_on: "2026-12-20".into(),
        }
    }

    fn row(kind: SanctionKind, ends_at: Option<i64>, lifted_at: Option<i64>) -> SanctionRow {
        SanctionRow {
            id: Uuid::from_u128(5),
            account_id: ACCOUNT,
            kind,
            reason: ActionReason::AbusivePlay,
            starts_at: NOW - 100,
            ends_at,
            lifted_at,
            lift_reason: lifted_at.map(|_| ReversalReason::EarlyRelease),
            issued_by: None,
            lifted_by: None,
        }
    }

    #[test]
    fn a_memo_is_optional_short_and_plain() {
        assert_eq!(memo(None), Ok(None));
        assert_eq!(memo(Some("   ")), Ok(None));
        assert_eq!(
            memo(Some("  신고 R-2291 확인  ")),
            Ok(Some("신고 R-2291 확인".into()))
        );
        assert_eq!(memo(Some(&"가".repeat(200))), Ok(Some("가".repeat(200))));
        assert_eq!(memo(Some(&"가".repeat(201))), Err(AdminError::Invalid));
        // Two hundred family emoji are 200 graphemes but far more bytes than a note needs.
        assert_eq!(memo(Some(&"👨‍👩‍👧‍👦".repeat(200))), Err(AdminError::Invalid));
        for hidden in ["line\nbreak", "zero\u{200b}width", "bidi\u{202e}txet"] {
            assert_eq!(memo(Some(hidden)), Err(AdminError::Invalid), "{hidden:?}");
        }
        assert_eq!(memo(Some(&"a".repeat(9000))), Err(AdminError::Invalid));
    }

    #[test]
    fn the_retyped_target_is_the_current_name_or_the_end_of_the_id() {
        let named = summary(Some("밤하늘Jiroe"));
        assert!(confirms("밤하늘Jiroe", &named));
        assert!(confirms("  밤하늘jiroe ", &named));
        // A decomposed Hangul spelling is the same name.
        assert!(confirms("\u{1107}\u{1161}\u{11B7}하늘Jiroe", &named));
        assert!(!confirms("밤하늘", &named));
        assert!(!confirms("7d2b44", &named));
        let unnamed = summary(None);
        assert!(confirms("7d2b44", &unnamed));
        assert!(confirms("7D2B44", &unnamed));
        assert!(!confirms("d2b44", &unnamed));
        assert!(!confirms("", &unnamed));
        assert!(!confirms(&"7d2b44".repeat(400), &unnamed));
    }

    #[test]
    fn permanent_measures_and_their_lifting_need_the_owner_permission() {
        let suspend = |duration| OpsCommand::AccountSuspend {
            account_id: ACCOUNT,
            duration,
            reason: ActionReason::AbusivePlay,
        };
        let lift = OpsCommand::SanctionLift {
            sanction_id: Uuid::from_u128(5),
            reason: ReversalReason::AppealAccepted,
        };
        assert_eq!(
            command_permission(&suspend(SanctionDuration::Days30), false),
            Permission::IssueSanctions
        );
        assert_eq!(
            command_permission(&suspend(SanctionDuration::Permanent), false),
            Permission::IssuePermanentSanctions
        );
        assert_eq!(command_permission(&lift, false), Permission::IssueSanctions);
        assert_eq!(
            command_permission(&lift, true),
            Permission::IssuePermanentSanctions
        );
        assert_eq!(
            prerequisite(&suspend(SanctionDuration::Permanent)),
            Prerequisite::Account(ACCOUNT)
        );
        assert_eq!(
            prerequisite(&suspend(SanctionDuration::Days1)),
            Prerequisite::Nothing
        );
        assert_eq!(
            prerequisite(&lift),
            Prerequisite::Sanction(Uuid::from_u128(5))
        );
        assert!(row(SanctionKind::PlaySuspension, None, None).permanent());
        assert!(!row(SanctionKind::PlaySuspension, Some(NOW + 9), None).permanent());
        assert!(!row(SanctionKind::NicknameReset, None, None).permanent());
    }

    #[test]
    fn a_sanction_is_active_until_it_ends_or_is_lifted() {
        use SanctionKind::*;
        assert_eq!(
            row(PlaySuspension, Some(NOW + 1), None).state(NOW),
            SanctionState::Active
        );
        assert_eq!(
            row(PlaySuspension, Some(NOW), None).state(NOW),
            SanctionState::Ended
        );
        assert_eq!(
            row(RankingExclusion, None, None).state(NOW),
            SanctionState::Active
        );
        assert_eq!(
            row(RankingExclusion, None, Some(NOW - 1)).state(NOW),
            SanctionState::Lifted
        );
        assert_eq!(
            row(NicknameReset, Some(NOW - 100), None).state(NOW),
            SanctionState::Applied
        );
    }

    #[test]
    fn every_command_is_audited_with_its_own_action_target_and_reason() {
        let id = Uuid::from_u128(5);
        let cases = [
            (
                OpsCommand::AccountResetNickname {
                    account_id: ACCOUNT,
                    reason: ActionReason::OffensiveNickname,
                },
                AuditAction::NicknameReset,
                AuditTarget::Account(ACCOUNT),
                "offensive_nickname",
                None,
            ),
            (
                OpsCommand::AccountSuspend {
                    account_id: ACCOUNT,
                    duration: SanctionDuration::Days7,
                    reason: ActionReason::AbusivePlay,
                },
                AuditAction::AccountSuspended,
                AuditTarget::Account(ACCOUNT),
                "abusive_play",
                Some(SanctionDuration::Days7),
            ),
            (
                OpsCommand::AccountExcludeRanking {
                    account_id: ACCOUNT,
                    duration: SanctionDuration::Permanent,
                    reason: ActionReason::CheatingSuspected,
                },
                AuditAction::RankingExcluded,
                AuditTarget::Account(ACCOUNT),
                "cheating_suspected",
                Some(SanctionDuration::Permanent),
            ),
            (
                OpsCommand::SanctionLift {
                    sanction_id: id,
                    reason: ReversalReason::EarlyRelease,
                },
                AuditAction::SanctionLifted,
                AuditTarget::Sanction(id),
                "early_release",
                None,
            ),
            (
                OpsCommand::DailyInvalidate {
                    completion_id: id,
                    reason: ActionReason::CheatingSuspected,
                },
                AuditAction::DailyInvalidated,
                AuditTarget::DailyRecord(id),
                "cheating_suspected",
                None,
            ),
            (
                OpsCommand::DailyRestore {
                    completion_id: id,
                    reason: ReversalReason::IssuedInError,
                },
                AuditAction::DailyRestored,
                AuditTarget::DailyRecord(id),
                "issued_in_error",
                None,
            ),
        ];
        for (command, action, target, reason, duration) in cases {
            let audited = Audited::of(&command);
            assert_eq!(audited.action, action);
            assert_eq!(audited.target, target);
            assert_eq!(audited.reason, reason);
            let facts: Vec<_> = duration
                .map(|duration: SanctionDuration| ("duration", duration.as_str().to_owned()))
                .into_iter()
                .collect();
            assert_eq!(audited.facts, facts);
        }
        assert_eq!(AuditTarget::Sanction(id).parts().0, "sanction");
        assert_eq!(AuditTarget::DailyRecord(id).parts().0, "daily_record");
        let asked = AuditDetail::Command {
            facts: vec![("duration", "7d".into())],
            memo: Some("seen in R-2291".into()),
        };
        assert_eq!(
            asked.json(),
            json!({"duration": "7d", "memo": "seen in R-2291"})
        );
        let bare = AuditDetail::Command {
            facts: Vec::new(),
            memo: None,
        };
        assert_eq!(bare.json(), json!({}));
        let done = AuditDetail::Receipt {
            result: CommandResult::Applied,
            result_ref: Some(id),
        };
        assert_eq!(
            done.json(),
            json!({"result": "applied", "result_ref": id.to_string()})
        );
        let missing = AuditDetail::Receipt {
            result: CommandResult::NotFound,
            result_ref: None,
        };
        assert_eq!(missing.json(), json!({"result": "not_found"}));
        let command = OpsCommand::AccountResetNickname {
            account_id: ACCOUNT,
            reason: ActionReason::OffensiveNickname,
        };
        let key = Uuid::from_u128(3);
        let asked = AuditRecord::requested(
            Uuid::from_u128(1),
            Uuid::from_u128(2),
            key,
            &Audited::of(&command),
            None,
        );
        assert_eq!(asked.command_key, Some(key));
        assert_eq!(asked.outcome, liar_admin_protocol::AuditOutcome::Requested);
        assert_eq!(asked.reason, Some("offensive_nickname"));
        let settled = asked.settle(
            liar_admin_protocol::AuditOutcome::Failed,
            Some("not_received"),
            AuditDetail::None,
        );
        assert_eq!(
            (
                settled.request_id,
                settled.operator_id,
                settled.command_key,
                settled.target
            ),
            (
                asked.request_id,
                asked.operator_id,
                asked.command_key,
                asked.target.clone()
            )
        );
        assert_eq!(
            (settled.action, settled.reason),
            (AuditAction::NicknameReset, Some("not_received"))
        );
        for target in [
            AuditTarget::Account(ACCOUNT),
            AuditTarget::Sanction(id),
            AuditTarget::DailyRecord(id),
        ] {
            let (kind, reference) = target.parts();
            assert_eq!(AuditTarget::command(kind, &reference), Some(target));
        }
        assert_eq!(AuditTarget::command("operator", &id.to_string()), None);
        assert_eq!(AuditTarget::command("account", "not-an-id"), None);
    }

    #[test]
    fn notice_maintenance_and_switch_commands_have_their_own_permissions_and_audit_shape() {
        use liar_ops_protocol::service::{NoticeKind, NoticeText, ServiceReason, SwitchKey};
        let id = Uuid::from_u128(7);
        let texts = vec![
            NoticeText {
                locale: "en".into(),
                title: "Heads up".into(),
                body: "Rooms open later.".into(),
            },
            NoticeText {
                locale: "ko".into(),
                title: "안내".into(),
                body: "방은 나중에 열립니다.".into(),
            },
        ];
        let publish = |starts_at| OpsCommand::NoticePublish {
            notice_id: id,
            notice_kind: NoticeKind::Incident,
            starts_at,
            ends_at: NOW + 3_600,
            texts: texts.clone(),
            reason: ServiceReason::IncidentResponse,
        };
        let withdraw = OpsCommand::NoticeWithdraw {
            notice_id: id,
            reason: ServiceReason::IssuedInError,
        };
        let schedule = OpsCommand::MaintenanceSchedule {
            window_id: id,
            starts_at: NOW + 600,
            ends_at: NOW + 1_800,
            texts: texts.clone(),
            reason: ServiceReason::PlannedMaintenance,
        };
        let cancel = OpsCommand::MaintenanceCancel {
            window_id: id,
            reason: ServiceReason::PlannedMaintenance,
        };
        let end = OpsCommand::MaintenanceEndNow {
            window_id: id,
            reason: ServiceReason::PlannedMaintenance,
        };
        let switch = OpsCommand::SwitchSet {
            key: SwitchKey::BotBackfill,
            enabled: false,
            revision: 4,
            reason: ServiceReason::AbuseMitigation,
        };
        for command in [publish(None), withdraw.clone()] {
            assert_eq!(
                command_permission(&command, false),
                Permission::ManageNotices
            );
            assert_eq!(entry_permission(&command), Permission::ManageNotices);
        }
        for command in [
            schedule.clone(),
            cancel.clone(),
            end.clone(),
            switch.clone(),
        ] {
            assert_eq!(
                command_permission(&command, false),
                Permission::ManageService
            );
            assert_eq!(entry_permission(&command), Permission::ManageService);
            assert_eq!(prerequisite(&command), Prerequisite::Nothing);
        }
        let lift = OpsCommand::SanctionLift {
            sanction_id: id,
            reason: ReversalReason::IssuedInError,
        };
        // A lift is admitted as a moderator's and asks for more once its target is read.
        assert_eq!(entry_permission(&lift), Permission::IssueSanctions);
        let facts = |pairs: &[(&'static str, &str)]| -> Vec<(&'static str, String)> {
            pairs
                .iter()
                .map(|(name, value)| (*name, (*value).to_owned()))
                .collect()
        };
        let ends = (NOW + 3_600).to_string();
        let cases = [
            (
                publish(Some(NOW)),
                AuditAction::NoticePublished,
                AuditTarget::Notice(id),
                "incident_response",
                facts(&[
                    ("notice_kind", "incident"),
                    ("starts_at", &NOW.to_string()),
                    ("ends_at", &ends),
                    ("locales", "en,ko"),
                ]),
            ),
            (
                publish(None),
                AuditAction::NoticePublished,
                AuditTarget::Notice(id),
                "incident_response",
                facts(&[
                    ("notice_kind", "incident"),
                    ("ends_at", &ends),
                    ("locales", "en,ko"),
                ]),
            ),
            (
                withdraw,
                AuditAction::NoticeWithdrawn,
                AuditTarget::Notice(id),
                "issued_in_error",
                Vec::new(),
            ),
            (
                schedule,
                AuditAction::MaintenanceScheduled,
                AuditTarget::MaintenanceWindow(id),
                "planned_maintenance",
                facts(&[
                    ("starts_at", &(NOW + 600).to_string()),
                    ("ends_at", &(NOW + 1_800).to_string()),
                    ("locales", "en,ko"),
                ]),
            ),
            (
                cancel,
                AuditAction::MaintenanceCancelled,
                AuditTarget::MaintenanceWindow(id),
                "planned_maintenance",
                Vec::new(),
            ),
            (
                end,
                AuditAction::MaintenanceEnded,
                AuditTarget::MaintenanceWindow(id),
                "planned_maintenance",
                Vec::new(),
            ),
            (
                switch,
                AuditAction::SwitchChanged,
                AuditTarget::Switch(SwitchKey::BotBackfill),
                "abuse_mitigation",
                facts(&[("enabled", "false"), ("revision", "4")]),
            ),
        ];
        for (command, action, target, reason, expected) in cases {
            let audited = Audited::of(&command);
            assert_eq!(audited.action, action, "{}", command.kind());
            assert_eq!(audited.target, target);
            assert_eq!(audited.reason, reason);
            assert_eq!(audited.facts, expected, "{}", command.kind());
        }
        let asked = AuditDetail::Command {
            facts: facts(&[("enabled", "false"), ("revision", "4")]),
            memo: Some("queue stuck".into()),
        };
        assert_eq!(
            asked.json(),
            json!({"enabled": "false", "revision": "4", "memo": "queue stuck"})
        );
        for target in [
            AuditTarget::Notice(id),
            AuditTarget::MaintenanceWindow(id),
            AuditTarget::Switch(SwitchKey::Ads),
        ] {
            let (kind, reference) = target.parts();
            assert_eq!(AuditTarget::command(kind, &reference), Some(target));
        }
        assert_eq!(
            AuditTarget::parts(&AuditTarget::Switch(SwitchKey::Ads)).1,
            "ads"
        );
        assert_eq!(AuditTarget::command("switch", "lights"), None);
        assert_eq!(AuditTarget::command("notice", "ads"), None);
    }

    #[test]
    fn report_and_room_commands_are_moderated_and_audited_on_their_own_targets() {
        use liar_ops_protocol::commands::{DismissReason, ReportResolution};
        let id = Uuid::from_u128(0x5555_6666_7777_4888_8999_aaaa_bbbb_cccc);
        let sanction = Uuid::from_u128(0x6666_7777_8888_4999_8aaa_bbbb_cccc_dddd);
        let cases = [
            (
                OpsCommand::ReportResolve {
                    report_id: id,
                    resolution: ReportResolution::Dismissed {
                        reason: DismissReason::InsufficientEvidence,
                    },
                },
                AuditAction::ReportResolved,
                AuditTarget::Report(id),
                "insufficient_evidence",
                vec![("outcome", "dismissed".to_owned())],
            ),
            (
                OpsCommand::ReportResolve {
                    report_id: id,
                    resolution: ReportResolution::Actioned {
                        reason: ActionReason::AbusivePlay,
                        sanction_id: Some(sanction),
                    },
                },
                AuditAction::ReportResolved,
                AuditTarget::Report(id),
                "abusive_play",
                vec![
                    ("outcome", "actioned".to_owned()),
                    ("sanction_id", sanction.to_string()),
                ],
            ),
            (
                OpsCommand::RoomClose {
                    room_id: id,
                    reason: ActionReason::OffensiveRoomName,
                },
                AuditAction::RoomClosed,
                AuditTarget::Room(id),
                "offensive_room_name",
                Vec::new(),
            ),
            (
                OpsCommand::RoomResetName {
                    room_id: id,
                    reason: ActionReason::OffensiveRoomName,
                },
                AuditAction::RoomNameReset,
                AuditTarget::Room(id),
                "offensive_room_name",
                Vec::new(),
            ),
        ];
        for (command, action, target, reason, facts) in cases {
            assert_eq!(
                command_permission(&command, false),
                Permission::IssueSanctions
            );
            assert_eq!(prerequisite(&command), Prerequisite::Nothing);
            let audited = Audited::of(&command);
            assert_eq!(audited.action, action, "{}", command.kind());
            assert_eq!(audited.target, target);
            assert_eq!(audited.reason, reason);
            assert_eq!(audited.facts, facts, "{}", command.kind());
            let (kind, reference) = target.parts();
            assert_eq!(AuditTarget::command(kind, &reference), Some(target));
        }
        assert_eq!(
            [
                AuditAction::ReportResolved,
                AuditAction::RoomClosed,
                AuditAction::RoomNameReset
            ]
            .map(AuditAction::as_str),
            ["report.resolve", "room.close", "room.reset_name"]
        );
        assert_eq!(AuditTarget::command("room", "not-an-id"), None);
    }

    #[test]
    fn a_match_void_is_the_owners_with_a_fresh_passkey_and_audited_on_the_match() {
        use liar_ops_protocol::commands::VoidReason;
        let id = Uuid::from_u128(0x5555_6666_7777_4888_8999_aaaa_bbbb_cccc);
        let command = OpsCommand::MatchVoid {
            match_id: id,
            reason: VoidReason::CheatingSuspected,
        };
        let permission = command_permission(&command, false);
        assert_eq!(permission, Permission::VoidMatches);
        assert_eq!(entry_permission(&command), Permission::VoidMatches);
        assert!(permission.requires_reauth());
        assert_eq!(prerequisite(&command), Prerequisite::MatchTail(id));
        let retype = Retype::MatchTail(id);
        for typed in ["bbcccc", " BBCCCC ", "bBcCcC"] {
            assert!(retype.confirms(typed), "{typed}");
        }
        for typed in [
            "",
            "bcccc",
            "abbcccc",
            "bbcccd",
            &format!("{}bbcccc", " ".repeat(60)),
        ] {
            assert!(!retype.confirms(typed), "{typed}");
        }
        let audited = Audited::of(&command);
        assert_eq!(
            (audited.action, audited.target.clone(), audited.reason),
            (
                AuditAction::MatchVoided,
                AuditTarget::Match(id),
                "cheating_suspected"
            )
        );
        assert!(audited.facts.is_empty());
        assert_eq!(AuditAction::MatchVoided.as_str(), "match.void");
        let (kind, reference) = audited.target.parts();
        assert_eq!(AuditTarget::command(kind, &reference), Some(audited.target));
    }

    #[test]
    fn a_report_page_continues_after_its_last_row_and_the_summary_keeps_every_reason() {
        use liar_admin_protocol::{ActionReason, ReportReasonCount, ReportStatus};
        let id = Uuid::from_u128(0x1234_5678_9abc_4def_8123_4567_89ab_cdef);
        let cursor = ReportCursor {
            created_at: 1_800_000_000,
            id,
        };
        assert_eq!(ReportCursor::parse(&cursor.encode()), Ok(cursor));
        for value in [
            "",
            "1800000000",
            ":12345678-9abc-4def-8123-456789abcdef",
            "-1:12345678-9abc-4def-8123-456789abcdef",
            "+1:12345678-9abc-4def-8123-456789abcdef",
            " 1:12345678-9abc-4def-8123-456789abcdef",
            "1234567890123:12345678-9abc-4def-8123-456789abcdef",
            "1:not-an-id",
        ] {
            assert_eq!(
                ReportCursor::parse(value),
                Err(AdminError::Invalid),
                "{value}"
            );
        }
        assert_eq!(ReportFilter::default(), ReportFilter::Open);
        assert!(ReportFilter::Open.oldest_first());
        assert_eq!(
            [
                ReportFilter::Open,
                ReportFilter::Actioned,
                ReportFilter::Dismissed,
                ReportFilter::All
            ]
            .map(|filter| (filter.status(), filter.oldest_first())),
            [
                (Some(ReportStatus::Open), true),
                (Some(ReportStatus::Actioned), false),
                (Some(ReportStatus::Dismissed), false),
                (None, false),
            ]
        );
        let counts = ReportCounts {
            open: 3,
            received_day: 1,
            overdue: 1,
            open_by_reason: vec![ReportReasonCount {
                reason: ActionReason::AbusivePlay,
                open: 3,
            }],
            resolved_month: 7,
            resolution_p90: Some(36_000),
        };
        let summary = counts.summary();
        assert_eq!(
            summary
                .by_reason
                .iter()
                .map(|count| (count.reason, count.open))
                .collect::<Vec<_>>(),
            ActionReason::ALL
                .map(|reason| (
                    reason,
                    if reason == ActionReason::AbusivePlay {
                        3
                    } else {
                        0
                    }
                ))
                .to_vec()
        );
        assert_eq!(
            (summary.open, summary.received_day, summary.overdue),
            (3, 1, 1)
        );
        assert_eq!(
            (summary.resolved_month, summary.resolution_p90),
            (7, Some(36_000))
        );
    }
}

mod service_summary {
    use super::*;
    use liar_admin_protocol::{
        NoticeState, ServiceNoticeKind, ServiceReason, SwitchKey, WindowSpan, WindowState,
    };

    fn window(state: WindowState, starts_at: i64, ends_at: i64) -> WindowRow {
        WindowRow {
            id: Uuid::new_v4(),
            state,
            starts_at,
            ends_at,
            ended_early: false,
            reason: ServiceReason::PlannedMaintenance,
            close_reason: None,
            created_by: None,
            closed_by: None,
        }
    }

    fn notice(state: NoticeState) -> NoticeRow {
        NoticeRow {
            id: Uuid::new_v4(),
            kind: ServiceNoticeKind::Info,
            state,
            starts_at: 0,
            ends_at: 1,
            withdrawn_at: None,
            reason: ServiceReason::ServiceAnnouncement,
            created_by: None,
            withdrawn_by: None,
            texts: Vec::new(),
        }
    }

    fn switch(key: SwitchKey, enabled: bool) -> SwitchRow {
        SwitchRow {
            key,
            enabled,
            revision: 0,
            reason: None,
            updated_at: None,
            updated_by: None,
        }
    }

    fn span(row: &WindowRow) -> WindowSpan {
        WindowSpan {
            id: row.id,
            starts_at: row.starts_at,
            ends_at: row.ends_at,
        }
    }

    #[test]
    fn the_window_that_holds_admission_longest_and_the_next_to_start_are_named() {
        let short = window(WindowState::Active, 100, 200);
        let long = window(WindowState::Active, 150, 900);
        let next = window(WindowState::Scheduled, 1_000, 1_100);
        let after = window(WindowState::Scheduled, 5_000, 5_100);
        let rows = ServiceRows {
            // Newest start first, as the view gives them.
            windows: vec![
                after.clone(),
                next.clone(),
                long.clone(),
                short,
                window(WindowState::Cancelled, 2_000, 2_100),
                window(WindowState::Ended, 0, 50),
            ],
            notices: vec![
                notice(NoticeState::Showing),
                notice(NoticeState::Scheduled),
                notice(NoticeState::Showing),
                notice(NoticeState::Withdrawn),
                notice(NoticeState::Ended),
            ],
            // Out of order on purpose: the summary follows the game's order.
            switches: vec![
                switch(SwitchKey::Ads, false),
                switch(SwitchKey::QuickMatch, true),
                switch(SwitchKey::PlayerReports, false),
                switch(SwitchKey::FriendRooms, false),
            ],
        };
        let summary = rows.summary();
        assert_eq!(summary.active_window, Some(span(&long)));
        assert_eq!(summary.next_window, Some(span(&next)));
        assert_eq!((summary.showing_notices, summary.scheduled_notices), (2, 1));
        assert_eq!(
            summary.disabled_switches,
            [
                SwitchKey::FriendRooms,
                SwitchKey::PlayerReports,
                SwitchKey::Ads
            ]
        );
    }

    #[test]
    fn a_quiet_service_has_no_window_and_nothing_off() {
        let rows = ServiceRows {
            windows: vec![
                window(WindowState::Ended, 0, 50),
                window(WindowState::Cancelled, 60, 70),
            ],
            notices: Vec::new(),
            switches: SwitchKey::ALL.map(|key| switch(key, true)).to_vec(),
        };
        let summary = rows.summary();
        assert_eq!(
            (
                summary.active_window,
                summary.next_window,
                summary.showing_notices,
                summary.scheduled_notices,
                summary.disabled_switches.len()
            ),
            (None, None, 0, 0, 0)
        );
    }
}

mod reconciliation {
    use super::*;
    use std::collections::HashSet;

    fn row(accepted_at: i64) -> ReceiptRow {
        ReceiptRow {
            command_key: Uuid::new_v4(),
            command_kind: "sanction_issue".into(),
            accepted_at,
        }
    }

    #[test]
    fn every_receipt_counts_once_and_the_missing_are_listed_oldest_first_up_to_fifty() {
        let rows: Vec<_> = (0..60).map(row).collect();
        // Every third receipt has its audit.
        let audited: HashSet<_> = rows.iter().step_by(3).map(|row| row.command_key).collect();
        let window = ReceiptWindow {
            from: -10,
            until: 100,
            receipts: rows.clone(),
        };
        let view = window.reconcile(&audited, 500);
        assert_eq!(
            (view.now, view.from, view.until, view.receipts, view.audited),
            (500, -10, 100, 60, 20)
        );
        let missing: Vec<_> = rows
            .iter()
            .filter(|row| !audited.contains(&row.command_key))
            .take(MISSING_SHOWN)
            .map(|row| (row.command_key, row.accepted_at))
            .collect();
        assert_eq!(
            view.missing
                .iter()
                .map(|row| (row.command_key, row.accepted_at))
                .collect::<Vec<_>>(),
            missing
        );
        assert_eq!(view.missing.len(), 40);
    }

    #[test]
    fn a_week_without_commands_has_nothing_to_compare() {
        let window = ReceiptWindow {
            from: 0,
            until: 1,
            receipts: Vec::new(),
        };
        let view = window.reconcile(&HashSet::new(), 2);
        assert_eq!((view.receipts, view.audited, view.missing.len()), (0, 0, 0));
    }

    #[test]
    fn at_most_fifty_are_listed_however_many_are_missing() {
        let window = ReceiptWindow {
            from: 0,
            until: 1,
            receipts: (0..80).map(row).collect(),
        };
        let view = window.reconcile(&HashSet::new(), 2);
        assert_eq!(
            (view.receipts, view.audited, view.missing.len()),
            (80, 0, 50)
        );
        assert_eq!(view.missing[49].accepted_at, 49);
    }
}
