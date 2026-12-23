use liar_ops_protocol::{
    Role,
    commands::{
        ActionReason, CommandReceipt, CommandRequest, CommandResult, OpsActor, OpsCommand,
        ReversalReason, SanctionDuration,
    },
};
use serde_json::json;
use uuid::Uuid;

const A: Uuid = Uuid::from_u128(0x1234_5678_9abc_4def_8123_4567_89ab_cdef);

#[test]
fn commands_travel_as_tagged_objects_with_codes_only() {
    let request = CommandRequest {
        command_key: A,
        actor: OpsActor {
            operator_id: A,
            role: Role::Moderator,
        },
        command: OpsCommand::AccountSuspend {
            account_id: A,
            duration: SanctionDuration::Days7,
            reason: ActionReason::AbusivePlay,
        },
    };
    let wire = serde_json::to_value(&request).unwrap();
    assert_eq!(
        wire,
        json!({"command_key": A, "actor": {"operator_id": A, "role": "moderator"},
               "command": {"kind": "account_suspend", "account_id": A, "duration": "7d",
                           "reason": "abusive_play"}})
    );
    assert_eq!(
        serde_json::from_value::<CommandRequest>(wire).unwrap(),
        request
    );
    for (command, wire) in [
        (
            OpsCommand::AccountResetNickname {
                account_id: A,
                reason: ActionReason::OffensiveNickname,
            },
            json!({"kind": "account_reset_nickname", "account_id": A, "reason": "offensive_nickname"}),
        ),
        (
            OpsCommand::AccountExcludeRanking {
                account_id: A,
                duration: SanctionDuration::Permanent,
                reason: ActionReason::CheatingSuspected,
            },
            json!({"kind": "account_exclude_ranking", "account_id": A, "duration": "permanent",
                   "reason": "cheating_suspected"}),
        ),
        (
            OpsCommand::SanctionLift {
                sanction_id: A,
                reason: ReversalReason::AppealAccepted,
            },
            json!({"kind": "sanction_lift", "sanction_id": A, "reason": "appeal_accepted"}),
        ),
        (
            OpsCommand::DailyInvalidate {
                completion_id: A,
                reason: ActionReason::CheatingSuspected,
            },
            json!({"kind": "daily_invalidate", "completion_id": A, "reason": "cheating_suspected"}),
        ),
        (
            OpsCommand::DailyRestore {
                completion_id: A,
                reason: ReversalReason::IssuedInError,
            },
            json!({"kind": "daily_restore", "completion_id": A, "reason": "issued_in_error"}),
        ),
    ] {
        assert_eq!(serde_json::to_value(&command).unwrap(), wire);
        assert_eq!(serde_json::from_value::<OpsCommand>(wire).unwrap(), command);
    }
}

#[test]
fn free_text_and_unknown_values_are_refused() {
    for wire in [
        json!({"kind": "account_suspend", "account_id": A, "duration": "2d", "reason": "abusive_play"}),
        json!({"kind": "account_suspend", "account_id": A, "duration": "7d", "reason": "rude"}),
        json!({"kind": "account_suspend", "account_id": A, "duration": "7d", "reason": "abusive_play",
               "memo": "said something"}),
        json!({"kind": "sanction_lift", "sanction_id": A, "reason": "abusive_play"}),
        json!({"kind": "daily_restore", "completion_id": A, "reason": "cheating_suspected"}),
        json!({"kind": "match_void", "match_id": A, "reason": "offensive_room_name"}),
        json!({"kind": "match_close", "match_id": A, "reason": "abusive_play"}),
    ] {
        assert!(
            serde_json::from_value::<OpsCommand>(wire.clone()).is_err(),
            "{wire}"
        );
    }
    let extra = json!({"command_key": A, "actor": {"operator_id": A, "role": "owner"},
                       "command": {"kind": "daily_restore", "completion_id": A, "reason": "issued_in_error"},
                       "note": "x"});
    assert!(serde_json::from_value::<CommandRequest>(extra).is_err());
}

#[test]
fn permanent_measures_need_an_owner_and_everything_else_a_moderator() {
    let suspend = |duration| OpsCommand::AccountSuspend {
        account_id: A,
        duration,
        reason: ActionReason::AbusivePlay,
    };
    let exclude = |duration| OpsCommand::AccountExcludeRanking {
        account_id: A,
        duration,
        reason: ActionReason::AbusivePlay,
    };
    for duration in [
        SanctionDuration::Days1,
        SanctionDuration::Days3,
        SanctionDuration::Days7,
        SanctionDuration::Days30,
    ] {
        assert_eq!(suspend(duration).required_role(), Role::Moderator);
        assert_eq!(exclude(duration).required_role(), Role::Moderator);
    }
    assert_eq!(
        suspend(SanctionDuration::Permanent).required_role(),
        Role::Owner
    );
    assert_eq!(
        exclude(SanctionDuration::Permanent).required_role(),
        Role::Owner
    );
    assert_eq!(
        [
            SanctionDuration::Days1,
            SanctionDuration::Days3,
            SanctionDuration::Days7,
            SanctionDuration::Days30,
            SanctionDuration::Permanent
        ]
        .map(SanctionDuration::days),
        [Some(1), Some(3), Some(7), Some(30), None]
    );
    for command in [
        OpsCommand::AccountResetNickname {
            account_id: A,
            reason: ActionReason::OffensiveNickname,
        },
        OpsCommand::SanctionLift {
            sanction_id: A,
            reason: ReversalReason::EarlyRelease,
        },
        OpsCommand::DailyInvalidate {
            completion_id: A,
            reason: ActionReason::CheatingSuspected,
        },
        OpsCommand::DailyRestore {
            completion_id: A,
            reason: ReversalReason::IssuedInError,
        },
    ] {
        assert_eq!(
            command.required_role(),
            Role::Moderator,
            "{}",
            command.kind()
        );
    }
    assert_eq!(
        ActionReason::ALL.map(ActionReason::as_str),
        [
            "offensive_nickname",
            "offensive_room_name",
            "abusive_play",
            "cheating_suspected"
        ]
    );
    assert_eq!(
        ReversalReason::ALL.map(ReversalReason::as_str),
        ["issued_in_error", "appeal_accepted", "early_release"]
    );
}

#[test]
fn a_receipt_names_the_result_and_what_it_refers_to() {
    let receipt = CommandReceipt {
        command_key: A,
        kind: "account_suspend".into(),
        result: CommandResult::Applied,
        result_ref: Some(A),
        accepted_at: 18000,
    };
    assert_eq!(
        serde_json::to_value(&receipt).unwrap(),
        json!({"command_key": A, "kind": "account_suspend", "result": "applied",
               "result_ref": A, "accepted_at": 18000})
    );
    assert_eq!(
        CommandResult::ALL.map(CommandResult::as_str),
        ["applied", "unchanged", "not_found", "conflict"]
    );
    assert_eq!(
        CommandResult::ALL.map(|result| CommandResult::parse(result.as_str())),
        CommandResult::ALL.map(Some)
    );
    assert_eq!(CommandResult::parse("deleted"), None);
}
