use liar_ops_protocol::{
    Role,
    commands::{ActionReason, CommandFamily, DismissReason, OpsCommand, ReportResolution},
};
use serde_json::json;
use uuid::Uuid;

const A: Uuid = Uuid::from_u128(0x1234_5678_9abc_4def_8123_4567_89ab_cdef);
const B: Uuid = Uuid::from_u128(0x2234_5678_9abc_4def_8123_4567_89ab_cdef);

#[test]
fn report_and_room_commands_travel_with_codes_only() {
    for (command, wire) in [
        (
            OpsCommand::ReportResolve {
                report_id: A,
                resolution: ReportResolution::Dismissed {
                    reason: DismissReason::NoViolation,
                },
            },
            json!({"kind": "report_resolve", "report_id": A,
                   "resolution": {"outcome": "dismissed", "reason": "no_violation"}}),
        ),
        (
            OpsCommand::ReportResolve {
                report_id: A,
                resolution: ReportResolution::Actioned {
                    reason: ActionReason::OffensiveRoomName,
                    sanction_id: None,
                },
            },
            json!({"kind": "report_resolve", "report_id": A,
                   "resolution": {"outcome": "actioned", "reason": "offensive_room_name",
                                  "sanction_id": null}}),
        ),
        (
            OpsCommand::ReportResolve {
                report_id: A,
                resolution: ReportResolution::Actioned {
                    reason: ActionReason::AbusivePlay,
                    sanction_id: Some(B),
                },
            },
            json!({"kind": "report_resolve", "report_id": A,
                   "resolution": {"outcome": "actioned", "reason": "abusive_play",
                                  "sanction_id": B}}),
        ),
        (
            OpsCommand::RoomClose {
                room_id: A,
                reason: ActionReason::OffensiveRoomName,
            },
            json!({"kind": "room_close", "room_id": A, "reason": "offensive_room_name"}),
        ),
        (
            OpsCommand::RoomResetName {
                room_id: A,
                reason: ActionReason::OffensiveRoomName,
            },
            json!({"kind": "room_reset_name", "room_id": A, "reason": "offensive_room_name"}),
        ),
    ] {
        assert_eq!(serde_json::to_value(&command).unwrap(), wire);
        assert_eq!(serde_json::from_value::<OpsCommand>(wire).unwrap(), command);
        // A moderator handles reports and rooms, under the same setting as sanctions.
        assert_eq!(command.required_role(), Role::Moderator);
        assert_eq!(command.family(), CommandFamily::Sanctions);
        assert_eq!(command.target(), Some(A));
        assert_eq!(command.clone().checked(), Some(command));
    }
    let kinds = [
        json!({"kind": "report_resolve", "report_id": A,
               "resolution": {"outcome": "dismissed", "reason": "no_violation"}}),
        json!({"kind": "room_close", "room_id": A, "reason": "abusive_play"}),
        json!({"kind": "room_reset_name", "room_id": A, "reason": "abusive_play"}),
    ]
    .map(|wire| serde_json::from_value::<OpsCommand>(wire).unwrap().kind());
    assert_eq!(kinds, ["report_resolve", "room_close", "room_reset_name"]);
}

#[test]
fn a_resolution_carries_no_text_and_only_the_reasons_of_its_outcome() {
    for wire in [
        // A dismissal links no measure and takes no reason for one.
        json!({"outcome": "dismissed", "reason": "no_violation", "sanction_id": B}),
        json!({"outcome": "dismissed", "reason": "abusive_play"}),
        json!({"outcome": "actioned", "reason": "no_violation", "sanction_id": null}),
        json!({"outcome": "actioned", "reason": "abusive_play", "note": "x"}),
        json!({"outcome": "escalated", "reason": "abusive_play"}),
        json!({"outcome": "dismissed"}),
        json!({"reason": "no_violation"}),
    ] {
        assert!(
            serde_json::from_value::<ReportResolution>(wire.clone()).is_err(),
            "{wire}"
        );
    }
    assert_eq!(
        serde_json::from_value::<ReportResolution>(
            json!({"outcome": "dismissed", "reason": "insufficient_evidence"})
        )
        .unwrap(),
        ReportResolution::Dismissed {
            reason: DismissReason::InsufficientEvidence
        }
    );
    assert!(
        serde_json::from_value::<OpsCommand>(
            json!({"kind": "room_close", "room_id": A, "reason": "abusive_play", "memo": "x"})
        )
        .is_err()
    );
    assert_eq!(
        DismissReason::ALL.map(DismissReason::as_str),
        ["no_violation", "insufficient_evidence"]
    );
    assert_eq!(
        ReportResolution::Dismissed {
            reason: DismissReason::NoViolation
        }
        .reason(),
        "no_violation"
    );
    assert_eq!(
        ReportResolution::Actioned {
            reason: ActionReason::CheatingSuspected,
            sanction_id: None
        }
        .reason(),
        "cheating_suspected"
    );
}

#[test]
fn nil_ids_are_refused_before_anything_is_applied() {
    for command in [
        OpsCommand::ReportResolve {
            report_id: Uuid::nil(),
            resolution: ReportResolution::Dismissed {
                reason: DismissReason::NoViolation,
            },
        },
        OpsCommand::ReportResolve {
            report_id: A,
            resolution: ReportResolution::Actioned {
                reason: ActionReason::AbusivePlay,
                sanction_id: Some(Uuid::nil()),
            },
        },
        OpsCommand::RoomClose {
            room_id: Uuid::nil(),
            reason: ActionReason::AbusivePlay,
        },
        OpsCommand::RoomResetName {
            room_id: Uuid::nil(),
            reason: ActionReason::OffensiveRoomName,
        },
    ] {
        assert_eq!(command.clone().checked(), None, "{command:?}");
    }
}
