use liar_ops_protocol::{
    Permission, Role,
    commands::{CommandFamily, OpsCommand, VoidReason},
};
use serde_json::json;
use uuid::Uuid;

const A: Uuid = Uuid::from_u128(0x1234_5678_9abc_4def_8123_4567_89ab_cdef);

#[test]
fn a_match_void_travels_with_the_whole_id_and_a_code_for_the_owner() {
    let command = OpsCommand::MatchVoid {
        match_id: A,
        reason: VoidReason::StuckMatch,
    };
    let wire = json!({"kind": "match_void", "match_id": A, "reason": "stuck_match"});
    assert_eq!(serde_json::to_value(&command).unwrap(), wire);
    assert_eq!(serde_json::from_value::<OpsCommand>(wire).unwrap(), command);
    assert_eq!(command.kind(), "match_void");
    assert_eq!(command.required_role(), Role::Owner);
    assert_eq!(command.family(), CommandFamily::Sanctions);
    assert_eq!(command.target(), Some(A));
    assert_eq!(command.clone().checked(), Some(command));
    assert_eq!(
        OpsCommand::MatchVoid {
            match_id: Uuid::nil(),
            reason: VoidReason::AbusivePlay,
        }
        .checked(),
        None
    );
    for wire in [
        json!({"kind": "match_void", "match_id": A, "reason": "offensive_nickname"}),
        json!({"kind": "match_void", "match_id": A}),
        json!({"kind": "match_void", "match_id": A, "reason": "stuck_match", "winner": 0}),
        json!({"kind": "match_void", "match_id": "e7fd", "reason": "stuck_match"}),
    ] {
        assert!(serde_json::from_value::<OpsCommand>(wire).is_err());
    }
    assert_eq!(
        VoidReason::ALL.map(VoidReason::as_str),
        ["cheating_suspected", "abusive_play", "stuck_match"]
    );
    for reason in VoidReason::ALL {
        assert_eq!(
            serde_json::to_value(reason).unwrap(),
            json!(reason.as_str())
        );
    }
}

#[test]
fn voiding_a_match_is_the_owners_alone_and_needs_a_fresh_passkey() {
    let permission = Permission::VoidMatches;
    assert_eq!(permission.as_str(), "void_matches");
    assert_eq!(permission.required_role(), Role::Owner);
    assert!(permission.requires_reauth());
    assert!(Role::Owner.permissions().contains(&permission));
    assert!(!Role::Moderator.permissions().contains(&permission));
    assert!(Permission::ALL.contains(&permission));
}
