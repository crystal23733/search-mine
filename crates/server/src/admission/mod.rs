//! Whether new play may start: operator maintenance windows and feature switches.
//!
//! The game server keeps notices, open windows and switches in memory. It reads them from the
//! database when it starts and again after each operations command applies, so nothing polls.
//! The gate itself is read from the windows and the wall clock, so it opens and closes on time
//! without a timer and comes back the same after a restart.
mod http;
mod postgres;

pub use http::{disabled_service_status_router, service_status_router};
pub use postgres::PgServiceSource;

use crate::{
    auth::AuthClock,
    operations::{CommandFuture, ServiceRefresh},
};
use liar_ops_protocol::service::{NoticeText, SwitchKey};
use liar_protocol::notices::{
    MaintenancePlan, SERVICE_STATUS_VERSION, ServiceFeatures, ServiceNotice, ServiceNoticeKind,
    ServiceStatusResponse,
};
use std::{
    collections::HashMap,
    future::Future,
    pin::Pin,
    sync::{
        Arc, RwLock,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};
use uuid::Uuid;

/// How often a failed read is tried again until it succeeds.
const RETRY: Duration = Duration::from_secs(1);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GateState {
    Open,
    /// A window is ahead; nothing is closed yet.
    Scheduled,
    /// A window is under way: no new play starts.
    Paused,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    Maintenance,
    FeatureDisabled,
}

/// Each way into play the gate decides on. Looking, leaving and finishing are not entries.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Entry {
    QuickMatch,
    /// Creating or joining a one-on-one room by code.
    FriendRoom,
    FriendReady,
    /// Creating, joining or starting a multiplayer room.
    Room,
    RoomReady,
    DailyStart,
    /// Saving a finished official attempt.
    DailySubmit,
}
impl Entry {
    const fn switch(self) -> Option<SwitchKey> {
        match self {
            Self::QuickMatch => Some(SwitchKey::QuickMatch),
            Self::FriendRoom => Some(SwitchKey::FriendRooms),
            Self::Room => Some(SwitchKey::MultiplayerRooms),
            Self::DailyStart | Self::DailySubmit => Some(SwitchKey::DailyOfficial),
            Self::FriendReady | Self::RoomReady => None,
        }
    }

    /// Results are still saved during maintenance.
    const fn closed_by_maintenance(self) -> bool {
        !matches!(self, Self::DailySubmit)
    }
}

/// A required dependency of every entry into play: there is no default that lets play through.
pub trait AdmissionGate: Send + Sync {
    fn state(&self) -> GateState;
    fn enabled(&self, key: SwitchKey) -> bool;

    /// Maintenance is what a player is told first, then a switched-off feature.
    fn admit(&self, entry: Entry) -> Result<(), Refusal> {
        if entry.closed_by_maintenance() && self.state() == GateState::Paused {
            return Err(Refusal::Maintenance);
        }
        match entry.switch() {
            Some(key) if !self.enabled(key) => Err(Refusal::FeatureDisabled),
            _ => Ok(()),
        }
    }
}

/// A notice that has not ended or been withdrawn. Times are seconds since the epoch.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Notice {
    pub id: Uuid,
    pub kind: ServiceNoticeKind,
    pub starts_at: i64,
    pub ends_at: i64,
    pub texts: Vec<NoticeText>,
}

/// A window that has not ended or been cancelled.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Window {
    pub id: Uuid,
    pub starts_at: i64,
    pub ends_at: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ServiceSnapshot {
    pub notices: Vec<Notice>,
    pub windows: Vec<Window>,
    pub switches: HashMap<SwitchKey, bool>,
}
impl ServiceSnapshot {
    /// Every switch on and nothing announced or scheduled, as a fresh database starts.
    pub fn open() -> Self {
        Self {
            notices: Vec::new(),
            windows: Vec::new(),
            switches: SwitchKey::ALL.into_iter().map(|key| (key, true)).collect(),
        }
    }

    pub fn with_switch(mut self, key: SwitchKey, enabled: bool) -> Self {
        self.switches.insert(key, enabled);
        self
    }

    pub fn state(&self, now: i64) -> GateState {
        if self.windows.iter().any(|window| window.covers(now)) {
            GateState::Paused
        } else if self.windows.iter().any(|window| now < window.starts_at) {
            GateState::Scheduled
        } else {
            GateState::Open
        }
    }

    pub fn enabled(&self, key: SwitchKey) -> bool {
        self.switches.get(&key).copied().unwrap_or(true)
    }

    pub fn status(&self, now: i64, locale: &str) -> ServiceStatusResponse {
        let mut shown: Vec<&Notice> = self
            .notices
            .iter()
            .filter(|notice| notice.starts_at <= now && now < notice.ends_at)
            .collect();
        shown.sort_by_key(|notice| (notice.starts_at, notice.id));
        let maintenance = self
            .windows
            .iter()
            .filter(|window| now < window.ends_at)
            .min_by_key(|window| (window.starts_at, window.id))
            .map(|window| MaintenancePlan {
                starts_at: window.starts_at,
                ends_at: window.ends_at,
                active: window.covers(now),
            });
        let on = |key| self.enabled(key);
        ServiceStatusResponse {
            v: SERVICE_STATUS_VERSION,
            server_time: now,
            notices: shown
                .into_iter()
                .filter_map(|notice| notice.shown(locale))
                .collect(),
            maintenance,
            features: ServiceFeatures {
                quick_match: on(SwitchKey::QuickMatch),
                friend_rooms: on(SwitchKey::FriendRooms),
                multiplayer_rooms: on(SwitchKey::MultiplayerRooms),
                bot_backfill: on(SwitchKey::BotBackfill),
                daily_official: on(SwitchKey::DailyOfficial),
                player_reports: on(SwitchKey::PlayerReports),
                ads: on(SwitchKey::Ads),
            },
        }
    }
}
impl Window {
    const fn covers(&self, now: i64) -> bool {
        self.starts_at <= now && now < self.ends_at
    }
}
impl Notice {
    fn shown(&self, locale: &str) -> Option<ServiceNotice> {
        let text = self
            .texts
            .iter()
            .find(|text| text.locale == locale)
            .or_else(|| self.texts.iter().find(|text| text.locale == "en"))?;
        Some(ServiceNotice {
            id: self.id.to_string(),
            kind: self.kind,
            locale: text.locale.clone(),
            title: text.title.clone(),
            body: text.body.clone(),
            starts_at: self.starts_at,
            ends_at: self.ends_at,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SourceUnavailable;

pub type SourceFuture<'a> =
    Pin<Box<dyn Future<Output = Result<ServiceSnapshot, SourceUnavailable>> + Send + 'a>>;

pub trait ServiceSource: Send + Sync {
    fn load(&self) -> SourceFuture<'_>;
}

struct Fixed(ServiceSnapshot);
impl ServiceSource for Fixed {
    fn load(&self) -> SourceFuture<'_> {
        let snapshot = self.0.clone();
        Box::pin(async move { Ok(snapshot) })
    }
}

/// The in-memory service state every entry, the operator snapshot and service-status read.
#[derive(Clone)]
pub struct ServiceControl {
    inner: Arc<Inner>,
    /// Reports are taken in only where the policy covers them (`LIAR_OPS_COMMANDS=enabled`).
    reports: bool,
}
struct Inner {
    source: Arc<dyn ServiceSource>,
    clock: Arc<dyn AuthClock>,
    snapshot: RwLock<ServiceSnapshot>,
    retrying: AtomicBool,
}
impl ServiceControl {
    pub fn new(
        source: Arc<dyn ServiceSource>,
        clock: Arc<dyn AuthClock>,
        snapshot: ServiceSnapshot,
    ) -> Self {
        Self {
            inner: Arc::new(Inner {
                source,
                clock,
                snapshot: RwLock::new(snapshot),
                retrying: AtomicBool::new(false),
            }),
            reports: false,
        }
    }

    /// Whether this server takes reports in. Players are told the same in service-status.
    pub fn taking_reports(mut self, taking: bool) -> Self {
        self.reports = taking;
        self
    }

    /// Whether reports are taken in at all; the operators' switch can still close them.
    pub const fn takes_reports(&self) -> bool {
        self.reports
    }

    /// A state that never changes, for a server without operations.
    pub fn fixed(snapshot: ServiceSnapshot, clock: Arc<dyn AuthClock>) -> Self {
        Self::new(Arc::new(Fixed(snapshot.clone())), clock, snapshot)
    }

    /// Reads the state before serving; a server that cannot does not start as if nothing were
    /// scheduled.
    pub async fn load(
        source: Arc<dyn ServiceSource>,
        clock: Arc<dyn AuthClock>,
    ) -> Result<Self, SourceUnavailable> {
        let snapshot = source.load().await?;
        Ok(Self::new(source, clock, snapshot))
    }

    /// Reads the state again. When it cannot, the last state stays and it is tried each second
    /// until a read succeeds; false says so.
    pub async fn refresh(&self) -> bool {
        match self.inner.source.load().await {
            Ok(snapshot) => {
                self.replace(snapshot);
                true
            }
            Err(SourceUnavailable) => {
                self.retry();
                false
            }
        }
    }

    pub fn status(&self, locale: &str) -> ServiceStatusResponse {
        let mut status = self.read(|snapshot| snapshot.status(self.inner.clock.now(), locale));
        status.features.player_reports &= self.reports;
        status
    }

    fn replace(&self, snapshot: ServiceSnapshot) {
        let mut current = self
            .inner
            .snapshot
            .write()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        *current = snapshot;
    }

    fn read<T>(&self, read: impl FnOnce(&ServiceSnapshot) -> T) -> T {
        let snapshot = self
            .inner
            .snapshot
            .read()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        read(&snapshot)
    }

    fn retry(&self) {
        if self.inner.retrying.swap(true, Ordering::SeqCst) {
            return;
        }
        let control = self.clone();
        tokio::spawn(async move {
            loop {
                tokio::time::sleep(RETRY).await;
                if let Ok(snapshot) = control.inner.source.load().await {
                    control.replace(snapshot);
                    control.inner.retrying.store(false, Ordering::SeqCst);
                    break;
                }
            }
        });
    }
}
impl AdmissionGate for ServiceControl {
    fn state(&self) -> GateState {
        self.read(|snapshot| snapshot.state(self.inner.clock.now()))
    }

    fn enabled(&self, key: SwitchKey) -> bool {
        self.read(|snapshot| snapshot.enabled(key))
    }
}
impl crate::reports::ReportSwitch for ServiceControl {
    fn accepting(&self) -> bool {
        self.reports && self.read(|snapshot| snapshot.enabled(SwitchKey::PlayerReports))
    }
}
impl ServiceRefresh for ServiceControl {
    fn refresh(&self) -> CommandFuture<'_, ()> {
        Box::pin(async move {
            ServiceControl::refresh(self).await;
        })
    }
}
