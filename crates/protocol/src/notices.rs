//! What anyone may read about the service right now: operator notices, the next maintenance
//! window and which features are on. No operator, reason, revision or note appears here.
use serde::{Deserialize, Serialize};
use ts_rs::TS;

pub const SERVICE_STATUS_PATH: &str = "/api/v1/service-status";
pub const SERVICE_STATUS_VERSION: u8 = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum ServiceNoticeKind {
    Info,
    Incident,
    Maintenance,
}

/// One notice in the asked language, or in English when it has no text in that language.
/// Times are seconds since the epoch.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct ServiceNotice {
    pub id: String,
    pub kind: ServiceNoticeKind,
    pub locale: String,
    pub title: String,
    pub body: String,
    #[ts(type = "number")]
    pub starts_at: i64,
    #[ts(type = "number")]
    pub ends_at: i64,
}

/// The window under way, or the one that starts first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct MaintenancePlan {
    #[ts(type = "number")]
    pub starts_at: i64,
    #[ts(type = "number")]
    pub ends_at: i64,
    pub active: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct ServiceFeatures {
    pub quick_match: bool,
    pub friend_rooms: bool,
    pub multiplayer_rooms: bool,
    pub bot_backfill: bool,
    pub daily_official: bool,
    pub player_reports: bool,
    pub ads: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct ServiceStatusResponse {
    pub v: u8,
    #[ts(type = "number")]
    pub server_time: i64,
    pub notices: Vec<ServiceNotice>,
    pub maintenance: Option<MaintenancePlan>,
    pub features: ServiceFeatures,
}

pub fn declarations(config: &ts_rs::Config) -> Vec<String> {
    vec![
        ServiceNoticeKind::decl(config),
        ServiceNotice::decl(config),
        MaintenancePlan::decl(config),
        ServiceFeatures::decl(config),
        ServiceStatusResponse::decl(config),
    ]
}
