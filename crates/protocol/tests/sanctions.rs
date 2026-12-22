use liar_protocol::{
    lobby::{LobbyErrorCode, LobbyRestricted},
    rooms::{ROOM_PROTOCOL_VERSION, RoomPayload, RoomResponse},
    sanctions::{
        AccountRestriction, DailyRestricted, RestrictedCode, RestrictionKind, RestrictionReason,
    },
};
use serde_json::json;

fn restriction(ends_at: Option<i64>) -> AccountRestriction {
    AccountRestriction {
        kind: RestrictionKind::PlaySuspension,
        ends_at,
        reason: RestrictionReason::AbusivePlay,
    }
}

#[test]
fn every_entry_point_names_the_restriction_in_its_own_envelope() {
    assert_eq!(
        serde_json::to_value(LobbyRestricted {
            error: LobbyErrorCode::AccountRestricted,
            restriction: restriction(Some(1_800_000_000)),
        })
        .unwrap(),
        json!({"error": "account_restricted", "restriction":
               {"kind": "play_suspension", "ends_at": 1_800_000_000, "reason": "abusive_play"}})
    );
    assert_eq!(
        serde_json::to_value(RoomResponse {
            v: ROOM_PROTOCOL_VERSION,
            server_time_ms: 5,
            payload: RoomPayload::Restricted {
                restriction: restriction(None),
            },
        })
        .unwrap(),
        json!({"v": ROOM_PROTOCOL_VERSION, "server_time_ms": 5, "payload": {"type": "restricted",
               "restriction": {"kind": "play_suspension", "ends_at": null, "reason": "abusive_play"}}})
    );
    assert_eq!(
        serde_json::to_value(DailyRestricted {
            code: RestrictedCode::AccountRestricted,
            restriction: restriction(Some(7)),
        })
        .unwrap(),
        json!({"code": "account_restricted", "restriction":
               {"kind": "play_suspension", "ends_at": 7, "reason": "abusive_play"}})
    );
}

#[test]
fn reasons_are_the_codes_operators_choose_from() {
    assert_eq!(
        RestrictionReason::ALL.map(RestrictionReason::as_str),
        [
            "offensive_nickname",
            "offensive_room_name",
            "abusive_play",
            "cheating_suspected"
        ]
    );
    for reason in RestrictionReason::ALL {
        assert_eq!(RestrictionReason::parse(reason.as_str()), Some(reason));
    }
    assert_eq!(RestrictionReason::parse("issued_in_error"), None);
    let types = liar_protocol::public_types();
    for name in ["AccountRestriction", "LobbyRestricted", "DailyRestricted"] {
        assert!(types.contains(&format!("type {name} =")), "{name}");
    }
}
