use liar_protocol::{
    reports::{
        MAX_REPORT_BYTES, REPORT_PROTOCOL_VERSION, ReportAccepted, ReportError, ReportRequest,
        ReportRestricted, ReportTarget, decode_report,
    },
    sanctions::{AccountRestriction, RestrictionKind, RestrictionReason},
};
use serde_json::json;
use uuid::Uuid;

const ID: &str = "3f2b5f8e-8a51-4c43-9a0e-5d2a6c1b7e90";

fn decode(value: serde_json::Value) -> Result<ReportRequest, ReportError> {
    decode_report(&serde_json::to_vec(&value).unwrap())
}

#[test]
fn a_report_names_its_context_by_id_and_seat_and_one_reason_code() {
    assert_eq!(
        decode(
            json!({"v":1,"context":{"kind":"match","match_id":ID,"seat":1},"reason":"abusive_play"})
        ),
        Ok(ReportRequest {
            target: ReportTarget::Match {
                match_id: Uuid::parse_str(ID).unwrap(),
                seat: 1,
            },
            reason: RestrictionReason::AbusivePlay,
        })
    );
    assert_eq!(
        decode(
            json!({"v":1,"context":{"kind":"room","room_id":ID,"seat":3},"reason":"offensive_room_name"})
        ),
        Ok(ReportRequest {
            target: ReportTarget::Room {
                room_id: Uuid::parse_str(ID).unwrap(),
                seat: 3,
            },
            reason: RestrictionReason::OffensiveRoomName,
        })
    );
    for reason in ["offensive_nickname", "cheating_suspected"] {
        assert!(
            decode(
                json!({"v":1,"context":{"kind":"match","match_id":ID,"seat":0},"reason":reason})
            )
            .is_ok()
        );
    }
    assert!(decode(json!({"v":1,"context":{"kind":"room","room_id":ID,"seat":0},"reason":"offensive_nickname"})).is_ok());
}

#[test]
fn free_text_unknown_fields_and_a_reason_that_does_not_fit_the_context_are_refused() {
    let malformed = [
        json!({"v":1,"context":{"kind":"match","match_id":ID,"seat":1},"reason":"abusive_play","text":"rude"}),
        json!({"v":1,"context":{"kind":"match","match_id":ID,"seat":1,"nickname":"Rude"},"reason":"abusive_play"}),
        json!({"v":1,"context":{"kind":"match","match_id":ID,"seat":1},"reason":"spam"}),
        json!({"v":1,"context":{"kind":"lobby","match_id":ID,"seat":1},"reason":"abusive_play"}),
        json!({"v":1,"context":{"kind":"match","match_id":ID},"reason":"abusive_play"}),
        json!({"v":1,"context":{"kind":"match","match_id":ID,"seat":4},"reason":"abusive_play"}),
        json!({"v":1,"context":{"kind":"match","match_id":ID,"seat":-1},"reason":"abusive_play"}),
        json!({"v":1,"context":{"kind":"match","match_id":ID.to_uppercase(),"seat":1},"reason":"abusive_play"}),
        json!({"v":1,"context":{"kind":"match","match_id":Uuid::nil().to_string(),"seat":1},"reason":"abusive_play"}),
        json!({"v":1,"context":{"kind":"room","room_id":"room","seat":1},"reason":"offensive_nickname"}),
        // Rooms are reported for what members see while waiting; play is reported from a match.
        json!({"v":1,"context":{"kind":"room","room_id":ID,"seat":1},"reason":"abusive_play"}),
        json!({"v":1,"context":{"kind":"room","room_id":ID,"seat":1},"reason":"cheating_suspected"}),
        // A match has no room name to report.
        json!({"v":1,"context":{"kind":"match","match_id":ID,"seat":1},"reason":"offensive_room_name"}),
    ];
    for value in malformed {
        assert_eq!(
            decode(value.clone()),
            Err(ReportError::Malformed),
            "{value}"
        );
    }
    assert_eq!(
        decode(
            json!({"v":2,"context":{"kind":"match","match_id":ID,"seat":1},"reason":"abusive_play"})
        ),
        Err(ReportError::UnsupportedVersion)
    );
    assert_eq!(
        decode_report(&vec![b' '; MAX_REPORT_BYTES + 1]),
        Err(ReportError::Malformed)
    );
    assert_eq!(decode_report(b"{"), Err(ReportError::Malformed));
}

#[test]
fn answers_say_only_whether_it_was_received() {
    assert_eq!(REPORT_PROTOCOL_VERSION, 1);
    assert_eq!(
        serde_json::to_value(ReportAccepted {
            v: REPORT_PROTOCOL_VERSION
        })
        .unwrap(),
        json!({"v":1})
    );
    for (error, code) in [
        (ReportError::Malformed, "malformed"),
        (ReportError::UnsupportedVersion, "unsupported_version"),
        (ReportError::Unauthorized, "unauthorized"),
        (ReportError::Forbidden, "forbidden"),
        (ReportError::NotFound, "not_found"),
        (ReportError::ReportLimit, "report_limit"),
        (ReportError::RateLimited, "rate_limited"),
        (ReportError::FeatureDisabled, "feature_disabled"),
        (ReportError::Unavailable, "unavailable"),
        (ReportError::AccountRestricted, "account_restricted"),
    ] {
        assert_eq!(serde_json::to_value(error).unwrap(), json!(code));
    }
    assert_eq!(
        serde_json::to_value(ReportRestricted {
            error: ReportError::AccountRestricted,
            restriction: AccountRestriction {
                kind: RestrictionKind::PlaySuspension,
                ends_at: None,
                reason: RestrictionReason::OffensiveNickname,
            },
        })
        .unwrap(),
        json!({"error":"account_restricted","restriction":
               {"kind":"play_suspension","ends_at":null,"reason":"offensive_nickname"}})
    );
}
