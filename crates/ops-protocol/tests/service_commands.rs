use liar_ops_protocol::{
    Role,
    commands::{CommandFamily, CommandResult, OpsCommand},
    service::{NOTICE_LOCALES, NoticeKind, NoticeText, ServiceReason, SwitchKey, notice_texts},
};
use serde_json::json;
use uuid::Uuid;

const A: Uuid = Uuid::from_u128(0x1234_5678_9abc_4def_8123_4567_89ab_cdef);
const HOUR: i64 = 3600;
const START: i64 = 1_800_000_000;

fn text(locale: &str, title: &str, body: &str) -> NoticeText {
    NoticeText {
        locale: locale.into(),
        title: title.into(),
        body: body.into(),
    }
}

fn english() -> Vec<NoticeText> {
    vec![text("en", "Maintenance", "Short pause for an update.")]
}

#[test]
fn service_commands_travel_as_tagged_objects_and_need_their_roles() {
    let cases = [
        (
            OpsCommand::NoticePublish {
                notice_id: A,
                notice_kind: NoticeKind::Incident,
                starts_at: None,
                ends_at: START,
                texts: english(),
                reason: ServiceReason::IncidentResponse,
            },
            json!({"kind": "notice_publish", "notice_id": A, "notice_kind": "incident",
                   "starts_at": null, "ends_at": START,
                   "texts": [{"locale": "en", "title": "Maintenance", "body": "Short pause for an update."}],
                   "reason": "incident_response"}),
            Role::Moderator,
        ),
        (
            OpsCommand::NoticeWithdraw {
                notice_id: A,
                reason: ServiceReason::IssuedInError,
            },
            json!({"kind": "notice_withdraw", "notice_id": A, "reason": "issued_in_error"}),
            Role::Moderator,
        ),
        (
            OpsCommand::MaintenanceSchedule {
                window_id: A,
                starts_at: START,
                ends_at: START + HOUR,
                texts: english(),
                reason: ServiceReason::PlannedMaintenance,
            },
            json!({"kind": "maintenance_schedule", "window_id": A, "starts_at": START,
                   "ends_at": START + HOUR,
                   "texts": [{"locale": "en", "title": "Maintenance", "body": "Short pause for an update."}],
                   "reason": "planned_maintenance"}),
            Role::Owner,
        ),
        (
            OpsCommand::MaintenanceCancel {
                window_id: A,
                reason: ServiceReason::ServiceAnnouncement,
            },
            json!({"kind": "maintenance_cancel", "window_id": A, "reason": "service_announcement"}),
            Role::Owner,
        ),
        (
            OpsCommand::MaintenanceEndNow {
                window_id: A,
                reason: ServiceReason::PlannedMaintenance,
            },
            json!({"kind": "maintenance_end_now", "window_id": A, "reason": "planned_maintenance"}),
            Role::Owner,
        ),
        (
            OpsCommand::SwitchSet {
                key: SwitchKey::BotBackfill,
                enabled: false,
                revision: 4,
                reason: ServiceReason::AbuseMitigation,
            },
            json!({"kind": "switch_set", "key": "bot_backfill", "enabled": false, "revision": 4,
                   "reason": "abuse_mitigation"}),
            Role::Owner,
        ),
    ];
    for (command, wire, role) in cases {
        assert_eq!(serde_json::to_value(&command).unwrap(), wire);
        assert_eq!(
            serde_json::from_value::<OpsCommand>(wire.clone()).unwrap(),
            command
        );
        assert_eq!(command.required_role(), role, "{}", command.kind());
        assert_eq!(command.family(), CommandFamily::Operations);
        let mut extra = wire;
        extra["memo"] = json!("note");
        assert!(serde_json::from_value::<OpsCommand>(extra).is_err());
    }
    assert_eq!(
        ServiceReason::ALL.map(ServiceReason::as_str),
        [
            "planned_maintenance",
            "incident_response",
            "service_announcement",
            "abuse_mitigation",
            "issued_in_error"
        ]
    );
    assert_eq!(
        SwitchKey::ALL.map(SwitchKey::as_str),
        [
            "quick_match",
            "friend_rooms",
            "multiplayer_rooms",
            "bot_backfill",
            "daily_official",
            "player_reports",
            "ads"
        ]
    );
    assert_eq!(SwitchKey::parse("ads"), Some(SwitchKey::Ads));
    assert_eq!(SwitchKey::parse("payments"), None);
    assert_eq!(
        OpsCommand::DailyRestore {
            completion_id: A,
            reason: liar_ops_protocol::commands::ReversalReason::IssuedInError,
        }
        .family(),
        CommandFamily::Sanctions
    );
    assert_eq!(
        CommandResult::parse("conflict"),
        Some(CommandResult::Conflict)
    );
}

#[test]
fn notice_texts_are_composed_trimmed_and_bounded_with_english_required() {
    let decomposed = "\u{1110}\u{1165}\u{11af} \u{1100}\u{1165}\u{11b7}\u{1109}\u{1161}";
    let texts = notice_texts(&[
        text("en", "  Maintenance ", "Line one\nLine two"),
        text("ko", decomposed, "본문"),
    ])
    .unwrap();
    assert_eq!(texts[0], text("en", "Maintenance", "Line one\nLine two"));
    assert_eq!(texts[1].title, "털 검사");
    assert_eq!(
        NOTICE_LOCALES,
        ["en", "ko", "ja", "zh-CN", "es", "pt-BR", "de", "fr"]
    );
    let all: Vec<_> = NOTICE_LOCALES
        .iter()
        .map(|locale| text(locale, "t", "b"))
        .collect();
    assert_eq!(notice_texts(&all).unwrap().len(), 8);

    let bounds = [
        ("a".repeat(40), "b".to_string(), true),
        ("a".repeat(41), "b".to_string(), false),
        ("가".repeat(40), "b".to_string(), true),
        ("t".to_string(), "b".repeat(280), true),
        ("t".to_string(), "b".repeat(281), false),
        // 280 graphemes but over the byte bound.
        (
            "t".to_string(),
            "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}".repeat(70),
            false,
        ),
        ("t".to_string(), "😀".repeat(280), true),
        ("t".to_string(), "1\n2\n3\n4\n5".to_string(), true),
        ("t".to_string(), "1\n2\n3\n4\n5\n6".to_string(), false),
        ("two\nlines".to_string(), "b".to_string(), false),
        ("t".to_string(), "tab\there".to_string(), false),
        ("t".to_string(), "zero\u{200b}width".to_string(), false),
        ("bidi\u{202e}".to_string(), "b".to_string(), false),
        ("   ".to_string(), "b".to_string(), false),
        ("t".to_string(), " ".to_string(), false),
    ];
    for (title, body, valid) in bounds {
        assert_eq!(
            notice_texts(&[text("en", &title, &body)]).is_ok(),
            valid,
            "{title:?} {body:?}"
        );
    }
    for wrong in [
        vec![text("ko", "제목", "본문")],
        vec![text("en", "t", "b"), text("en", "t", "b")],
        vec![text("en", "t", "b"), text("it", "t", "b")],
        vec![text("en", "t", "b"), text("zh-cn", "t", "b")],
        vec![],
    ] {
        assert!(notice_texts(&wrong).is_err(), "{wrong:?}");
    }
    let mut nine = all;
    nine.push(text("en", "t", "b"));
    assert!(notice_texts(&nine).is_err());
}

#[test]
fn a_checked_command_has_normalized_texts_and_a_window_of_the_allowed_shape() {
    let schedule = |starts_at: i64, ends_at: i64| OpsCommand::MaintenanceSchedule {
        window_id: A,
        starts_at,
        ends_at,
        texts: vec![text("en", " Update ", "b")],
        reason: ServiceReason::PlannedMaintenance,
    };
    let Some(OpsCommand::MaintenanceSchedule { texts, .. }) =
        schedule(START, START + 300).checked()
    else {
        panic!("five minutes is the shortest window");
    };
    assert_eq!(texts[0].title, "Update");
    assert!(schedule(START, START + 24 * HOUR).checked().is_some());
    for (starts, ends) in [
        (START, START + 299),
        (START, START + 24 * HOUR + 1),
        (START, START),
        (START, START - HOUR),
    ] {
        assert!(
            schedule(starts, ends).checked().is_none(),
            "{starts} {ends}"
        );
    }
    let publish =
        |starts_at: Option<i64>, ends_at: i64, texts: Vec<NoticeText>| OpsCommand::NoticePublish {
            notice_id: A,
            notice_kind: NoticeKind::Info,
            starts_at,
            ends_at,
            texts,
            reason: ServiceReason::ServiceAnnouncement,
        };
    assert!(publish(None, START, english()).checked().is_some());
    assert!(
        publish(Some(START), START + 30 * 24 * HOUR, english())
            .checked()
            .is_some()
    );
    assert!(
        publish(Some(START), START + 30 * 24 * HOUR + 1, english())
            .checked()
            .is_none()
    );
    assert!(publish(Some(START), START, english()).checked().is_none());
    assert!(publish(None, -1, english()).checked().is_none());
    assert!(
        publish(None, START, vec![text("ko", "t", "b")])
            .checked()
            .is_none()
    );
    let nil = OpsCommand::NoticeWithdraw {
        notice_id: Uuid::nil(),
        reason: ServiceReason::IssuedInError,
    };
    assert!(nil.checked().is_none());
    let switch = OpsCommand::SwitchSet {
        key: SwitchKey::Ads,
        enabled: true,
        revision: -1,
        reason: ServiceReason::IssuedInError,
    };
    assert!(switch.checked().is_none());
}
