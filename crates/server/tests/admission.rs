use liar_ops_protocol::service::{NoticeText, SwitchKey};
use liar_protocol::notices::{MaintenancePlan, ServiceNoticeKind};
use liar_server::{admission::*, auth::AuthClock};
use std::{
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicI64, AtomicUsize, Ordering},
    },
    time::Duration,
};
use uuid::Uuid;

struct Clock(AtomicI64);
impl AuthClock for Clock {
    fn now(&self) -> i64 {
        self.0.load(Ordering::SeqCst)
    }
}

struct Source {
    snapshot: Mutex<ServiceSnapshot>,
    broken: AtomicBool,
    loads: AtomicUsize,
}
impl ServiceSource for Source {
    fn load(&self) -> SourceFuture<'_> {
        Box::pin(async move {
            self.loads.fetch_add(1, Ordering::SeqCst);
            if self.broken.load(Ordering::SeqCst) {
                Err(SourceUnavailable)
            } else {
                Ok(self.snapshot.lock().unwrap().clone())
            }
        })
    }
}

fn text(locale: &str, title: &str) -> NoticeText {
    NoticeText {
        locale: locale.into(),
        title: title.into(),
        body: format!("{title} body"),
    }
}

fn notice(id: u128, kind: ServiceNoticeKind, starts_at: i64, ends_at: i64) -> Notice {
    Notice {
        id: Uuid::from_u128(id),
        kind,
        starts_at,
        ends_at,
        texts: vec![text("en", &format!("Notice {id}"))],
    }
}

fn window(id: u128, starts_at: i64, ends_at: i64) -> Window {
    Window {
        id: Uuid::from_u128(id),
        starts_at,
        ends_at,
    }
}

const ENTRIES: [Entry; 7] = [
    Entry::QuickMatch,
    Entry::FriendRoom,
    Entry::FriendReady,
    Entry::Room,
    Entry::RoomReady,
    Entry::DailyStart,
    Entry::DailySubmit,
];

#[test]
fn the_gate_is_read_from_the_windows_at_each_second() {
    let snapshot = ServiceSnapshot {
        windows: vec![window(1, 100, 200), window(2, 300, 400)],
        ..ServiceSnapshot::open()
    };
    for (now, state) in [
        (50, GateState::Scheduled),
        (99, GateState::Scheduled),
        (100, GateState::Paused),
        (199, GateState::Paused),
        // The first window is over; the second is still ahead.
        (200, GateState::Scheduled),
        (350, GateState::Paused),
        (400, GateState::Open),
    ] {
        assert_eq!(snapshot.state(now), state, "{now}");
    }
    assert_eq!(ServiceSnapshot::open().state(0), GateState::Open);
    for key in SwitchKey::ALL {
        assert!(ServiceSnapshot::open().enabled(key), "{}", key.as_str());
    }
}

#[test]
fn entries_follow_the_maintenance_and_switch_table() {
    let clock = Arc::new(Clock(AtomicI64::new(150)));
    let gate = |windows: Vec<Window>, off: &[SwitchKey]| {
        let mut snapshot = ServiceSnapshot {
            windows,
            ..ServiceSnapshot::open()
        };
        for key in off {
            snapshot = snapshot.with_switch(*key, false);
        }
        ServiceControl::fixed(snapshot, clock.clone())
    };
    let outcomes = |gate: &ServiceControl| -> Vec<Result<(), Refusal>> {
        ENTRIES.iter().map(|entry| gate.admit(*entry)).collect()
    };
    let ok = Ok(());
    let paused = Err(Refusal::Maintenance);
    let off = Err(Refusal::FeatureDisabled);
    assert_eq!(outcomes(&gate(vec![], &[])), vec![ok; 7]);
    // A window that has not started yet closes nothing.
    assert_eq!(outcomes(&gate(vec![window(1, 151, 400)], &[])), vec![ok; 7]);
    // Results are still saved during maintenance.
    assert_eq!(
        outcomes(&gate(vec![window(1, 150, 400)], &[])),
        vec![paused, paused, paused, paused, paused, paused, ok]
    );
    for (key, expected) in [
        (SwitchKey::QuickMatch, [off, ok, ok, ok, ok, ok, ok]),
        (SwitchKey::FriendRooms, [ok, off, ok, ok, ok, ok, ok]),
        (SwitchKey::MultiplayerRooms, [ok, ok, ok, off, ok, ok, ok]),
        (SwitchKey::DailyOfficial, [ok, ok, ok, ok, ok, off, off]),
        (SwitchKey::BotBackfill, [ok; 7]),
        (SwitchKey::PlayerReports, [ok; 7]),
        (SwitchKey::Ads, [ok; 7]),
    ] {
        assert_eq!(
            outcomes(&gate(vec![], &[key])),
            expected.to_vec(),
            "{}",
            key.as_str()
        );
    }
    // Maintenance is what a player is told first.
    assert_eq!(
        gate(vec![window(1, 100, 400)], &[SwitchKey::QuickMatch]).admit(Entry::QuickMatch),
        paused
    );
    assert!(!gate(vec![], &[SwitchKey::BotBackfill]).enabled(SwitchKey::BotBackfill));
    assert_eq!(
        gate(vec![window(1, 100, 400)], &[]).state(),
        GateState::Paused
    );
}

#[test]
fn status_shows_live_notices_in_the_asked_language_or_english() {
    let mut info = notice(3, ServiceNoticeKind::Info, 100, 300);
    info.texts.push(text("ko", "안내"));
    let snapshot = ServiceSnapshot {
        notices: vec![
            notice(9, ServiceNoticeKind::Incident, 150, 250),
            info,
            notice(5, ServiceNoticeKind::Maintenance, 100, 600),
            // Not started yet.
            notice(7, ServiceNoticeKind::Info, 400, 450),
        ],
        windows: vec![window(5, 500, 600)],
        ..ServiceSnapshot::open().with_switch(SwitchKey::Ads, false)
    };
    let status = snapshot.status(200, "ko");
    assert_eq!((status.v, status.server_time), (1, 200));
    let shown: Vec<_> = status
        .notices
        .iter()
        .map(|notice| {
            (
                notice.id.as_str(),
                notice.kind,
                notice.locale.as_str(),
                notice.title.as_str(),
            )
        })
        .collect();
    let id = |n: u128| Uuid::from_u128(n).to_string();
    let (three, five, nine) = (id(3), id(5), id(9));
    assert_eq!(
        shown,
        vec![
            (three.as_str(), ServiceNoticeKind::Info, "ko", "안내"),
            (
                five.as_str(),
                ServiceNoticeKind::Maintenance,
                "en",
                "Notice 5"
            ),
            (nine.as_str(), ServiceNoticeKind::Incident, "en", "Notice 9"),
        ]
    );
    assert_eq!(status.notices[0].body, "안내 body");
    assert_eq!(
        (status.notices[0].starts_at, status.notices[0].ends_at),
        (100, 300)
    );
    assert_eq!(
        status.maintenance,
        Some(MaintenancePlan {
            starts_at: 500,
            ends_at: 600,
            active: false
        })
    );
    assert!(!status.features.ads && status.features.quick_match);

    let during = snapshot.status(550, "ja");
    assert_eq!(during.notices.len(), 1);
    assert_eq!(during.notices[0].locale, "en");
    assert_eq!(
        during.maintenance,
        Some(MaintenancePlan {
            starts_at: 500,
            ends_at: 600,
            active: true
        })
    );
    let after = snapshot.status(600, "en");
    assert!(after.notices.is_empty() && after.maintenance.is_none());
    // The window that starts first is the one announced.
    let two = ServiceSnapshot {
        windows: vec![window(2, 900, 1000), window(1, 700, 800)],
        ..ServiceSnapshot::open()
    };
    assert_eq!(two.status(600, "en").maintenance.unwrap().starts_at, 700);
}

#[tokio::test(start_paused = true)]
async fn the_control_loads_refreshes_and_retries_until_it_reads_again() {
    let clock = Arc::new(Clock(AtomicI64::new(150)));
    let source = Arc::new(Source {
        snapshot: Mutex::new(ServiceSnapshot::open()),
        broken: AtomicBool::new(true),
        loads: AtomicUsize::new(0),
    });
    // A server that cannot read the windows does not start as if none were set.
    assert!(
        ServiceControl::load(source.clone(), clock.clone())
            .await
            .is_err()
    );
    source.broken.store(false, Ordering::SeqCst);
    let control = ServiceControl::load(source.clone(), clock.clone())
        .await
        .unwrap();
    assert!(control.enabled(SwitchKey::Ads));
    assert_eq!(control.state(), GateState::Open);

    *source.snapshot.lock().unwrap() = ServiceSnapshot::open().with_switch(SwitchKey::Ads, false);
    assert!(control.refresh().await);
    assert!(!control.enabled(SwitchKey::Ads));

    // A failed read keeps the last state and tries again each second until it reads.
    source.broken.store(true, Ordering::SeqCst);
    *source.snapshot.lock().unwrap() = ServiceSnapshot {
        windows: vec![window(1, 100, 200)],
        ..ServiceSnapshot::open()
    };
    let before = source.loads.load(Ordering::SeqCst);
    assert!(!control.refresh().await);
    assert_eq!(control.state(), GateState::Open);
    assert!(!control.enabled(SwitchKey::Ads));
    tokio::time::sleep(Duration::from_millis(2500)).await;
    assert!(source.loads.load(Ordering::SeqCst) >= before + 3);
    assert_eq!(control.state(), GateState::Open);
    source.broken.store(false, Ordering::SeqCst);
    tokio::time::sleep(Duration::from_millis(1100)).await;
    assert_eq!(control.state(), GateState::Paused);
    assert!(control.enabled(SwitchKey::Ads));
    // Once read, it stops asking.
    let settled = source.loads.load(Ordering::SeqCst);
    tokio::time::sleep(Duration::from_secs(5)).await;
    assert_eq!(source.loads.load(Ordering::SeqCst), settled);

    // The gate moves with the clock alone.
    clock.0.store(200, Ordering::SeqCst);
    assert_eq!(control.state(), GateState::Open);
    assert_eq!(control.status("ko").server_time, 200);
}

#[test]
fn reports_are_open_only_when_taken_in_and_switched_on() {
    use liar_server::reports::ReportSwitch;
    let clock = Arc::new(Clock(AtomicI64::new(150)));
    let closed = ServiceControl::fixed(ServiceSnapshot::open(), clock.clone());
    // Without the policy setting nothing takes reports in, and players are told so.
    assert!(!closed.accepting());
    assert!(!closed.status("en").features.player_reports);
    let open = closed.clone().taking_reports(true);
    assert!(open.accepting());
    assert!(open.status("en").features.player_reports);
    let off = ServiceControl::fixed(
        ServiceSnapshot::open().with_switch(SwitchKey::PlayerReports, false),
        clock,
    )
    .taking_reports(true);
    assert!(!off.accepting());
    assert!(!off.status("en").features.player_reports);
    // The other switches do not depend on it.
    assert!(closed.status("en").features.ads);
}
