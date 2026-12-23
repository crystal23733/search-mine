use liar_protocol::{lobby::LobbyErrorCode, notices::*, rooms::RoomWireError};
use serde_json::json;

fn status() -> ServiceStatusResponse {
    ServiceStatusResponse {
        v: SERVICE_STATUS_VERSION,
        server_time: 1_800_000_100,
        notices: vec![ServiceNotice {
            id: "7f3a2c91-5d0e-4b8a-9c11-3e6f0a7d2b44".into(),
            kind: ServiceNoticeKind::Maintenance,
            locale: "en".into(),
            title: "Maintenance".into(),
            body: "Back soon".into(),
            starts_at: 1_800_000_000,
            ends_at: 1_800_003_600,
        }],
        maintenance: Some(MaintenancePlan {
            starts_at: 1_800_001_800,
            ends_at: 1_800_003_600,
            active: false,
        }),
        features: ServiceFeatures {
            quick_match: true,
            friend_rooms: true,
            multiplayer_rooms: false,
            bot_backfill: true,
            daily_official: true,
            player_reports: true,
            ads: false,
        },
    }
}

#[test]
fn service_status_carries_live_notices_the_next_window_and_switch_values_only() {
    let value = serde_json::to_value(status()).unwrap();
    assert_eq!(
        value,
        json!({
            "v": 1,
            "server_time": 1_800_000_100_i64,
            "notices": [{
                "id": "7f3a2c91-5d0e-4b8a-9c11-3e6f0a7d2b44",
                "kind": "maintenance",
                "locale": "en",
                "title": "Maintenance",
                "body": "Back soon",
                "starts_at": 1_800_000_000_i64,
                "ends_at": 1_800_003_600_i64
            }],
            "maintenance": {"starts_at": 1_800_001_800_i64, "ends_at": 1_800_003_600_i64, "active": false},
            "features": {
                "quick_match": true, "friend_rooms": true, "multiplayer_rooms": false,
                "bot_backfill": true, "daily_official": true, "player_reports": true, "ads": false
            }
        })
    );
    assert_eq!(
        serde_json::from_value::<ServiceStatusResponse>(value.clone()).unwrap(),
        status()
    );
    let mut extra = value;
    extra["features"]["operator"] = json!("someone");
    assert!(serde_json::from_value::<ServiceStatusResponse>(extra).is_err());
    assert_eq!(SERVICE_STATUS_PATH, "/api/v1/service-status");
    for kind in ["info", "incident", "maintenance"] {
        assert!(serde_json::from_value::<ServiceNoticeKind>(json!(kind)).is_ok());
    }
}

#[test]
fn maintenance_and_switched_off_features_have_their_own_refusal_codes() {
    for (lobby, room, code) in [
        (
            LobbyErrorCode::Maintenance,
            RoomWireError::Maintenance,
            "maintenance",
        ),
        (
            LobbyErrorCode::FeatureDisabled,
            RoomWireError::FeatureDisabled,
            "feature_disabled",
        ),
    ] {
        assert_eq!(serde_json::to_value(lobby).unwrap(), json!(code));
        assert_eq!(serde_json::to_value(room).unwrap(), json!(code));
    }
}

#[test]
fn the_web_gets_the_service_status_types() {
    let types = liar_protocol::public_types();
    for name in [
        "ServiceStatusResponse",
        "ServiceNotice",
        "ServiceNoticeKind",
        "MaintenancePlan",
        "ServiceFeatures",
    ] {
        assert!(types.contains(&format!("export type {name} =")), "{name}");
    }
    assert!(types.contains("server_time: number"));
}
