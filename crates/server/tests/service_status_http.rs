use axum::{
    Router,
    body::{Body, to_bytes},
    http::{Request, StatusCode, header},
};
use liar_ops_protocol::service::{NoticeText, SwitchKey};
use liar_protocol::notices::ServiceNoticeKind;
use liar_server::{admission::*, auth::AuthClock};
use serde_json::{Value, json};
use std::sync::{
    Arc,
    atomic::{AtomicI64, Ordering},
};
use tower::ServiceExt;
use uuid::Uuid;

struct Clock(AtomicI64);
impl AuthClock for Clock {
    fn now(&self) -> i64 {
        self.0.load(Ordering::SeqCst)
    }
}

fn app() -> Router {
    let snapshot = ServiceSnapshot {
        notices: vec![Notice {
            id: Uuid::from_u128(7),
            kind: ServiceNoticeKind::Info,
            starts_at: 100,
            ends_at: 900,
            texts: vec![
                NoticeText {
                    locale: "en".into(),
                    title: "Update".into(),
                    body: "New season".into(),
                },
                NoticeText {
                    locale: "pt-BR".into(),
                    title: "Atualização".into(),
                    body: "Nova temporada".into(),
                },
            ],
        }],
        windows: vec![Window {
            id: Uuid::from_u128(8),
            starts_at: 600,
            ends_at: 700,
        }],
        ..ServiceSnapshot::open().with_switch(SwitchKey::Ads, false)
    };
    // A server that takes reports in, so every switch shows as set.
    service_status_router(
        ServiceControl::fixed(snapshot, Arc::new(Clock(AtomicI64::new(200)))).taking_reports(true),
    )
}

async fn get(app: Router, uri: &str) -> (StatusCode, Option<String>, Value) {
    let response = app
        .oneshot(Request::builder().uri(uri).body(Body::empty()).unwrap())
        .await
        .unwrap();
    let status = response.status();
    let cache = response
        .headers()
        .get(header::CACHE_CONTROL)
        .map(|value| value.to_str().unwrap().to_owned());
    assert_eq!(
        response.headers()[header::X_CONTENT_TYPE_OPTIONS],
        "nosniff"
    );
    assert_eq!(response.headers()[header::REFERRER_POLICY], "no-referrer");
    assert!(response.headers().get(header::SET_COOKIE).is_none());
    let body = to_bytes(response.into_body(), 65536).await.unwrap();
    (status, cache, serde_json::from_slice(&body).unwrap())
}

#[tokio::test]
async fn anyone_reads_notices_the_next_window_and_switches_for_fifteen_seconds() {
    let (status, cache, body) = get(app(), "/api/v1/service-status?locale=pt-BR").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(cache.as_deref(), Some("public, max-age=15"));
    assert_eq!(
        body,
        json!({
            "v": 1,
            "server_time": 200,
            "notices": [{
                "id": Uuid::from_u128(7).to_string(),
                "kind": "info",
                "locale": "pt-BR",
                "title": "Atualização",
                "body": "Nova temporada",
                "starts_at": 100,
                "ends_at": 900
            }],
            "maintenance": {"starts_at": 600, "ends_at": 700, "active": false},
            "features": {
                "quick_match": true, "friend_rooms": true, "multiplayer_rooms": true,
                "bot_backfill": true, "daily_official": true, "player_reports": true, "ads": false
            }
        })
    );
    // Without a language, or one with no text, it is English.
    for uri in ["/api/v1/service-status", "/api/v1/service-status?locale=ja"] {
        let (status, _, body) = get(app(), uri).await;
        assert_eq!(status, StatusCode::OK, "{uri}");
        assert_eq!(
            (&body["notices"][0]["locale"], &body["notices"][0]["title"]),
            (&json!("en"), &json!("Update")),
            "{uri}"
        );
    }
}

#[tokio::test]
async fn only_one_known_language_is_accepted_and_nothing_else_is_answered() {
    for uri in [
        "/api/v1/service-status?locale=it",
        "/api/v1/service-status?locale=",
        "/api/v1/service-status?locale=en&locale=ko",
        "/api/v1/service-status?locale=en&debug=1",
        "/api/v1/service-status?lang=en",
    ] {
        let (status, cache, body) = get(app(), uri).await;
        assert_eq!(
            (status, body),
            (StatusCode::BAD_REQUEST, json!({"error": "malformed"})),
            "{uri}"
        );
        assert_eq!(cache.as_deref(), Some("no-store"), "{uri}");
    }
    let posted = app()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/service-status")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(posted.status(), StatusCode::METHOD_NOT_ALLOWED);
}

#[tokio::test]
async fn without_a_database_the_status_is_unavailable_and_never_cached() {
    let (status, cache, body) = get(
        disabled_service_status_router(),
        "/api/v1/service-status?locale=ko",
    )
    .await;
    assert_eq!(
        (status, body),
        (
            StatusCode::SERVICE_UNAVAILABLE,
            json!({"error": "unavailable"})
        )
    );
    assert_eq!(cache.as_deref(), Some("no-store"));
}
