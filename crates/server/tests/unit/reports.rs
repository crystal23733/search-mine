use super::*;
use crate::sanctions::{GateFuture, GateUnavailable};
use liar_protocol::sanctions::RestrictionKind;
use std::sync::{
    Mutex,
    atomic::{AtomicBool, Ordering},
};

const REPORTER: Uuid = Uuid::from_u128(1);
const TARGET: Uuid = Uuid::from_u128(2);
const ROOM: Uuid = Uuid::from_u128(30);
const MATCH: Uuid = Uuid::from_u128(40);

#[derive(Default)]
struct Store {
    filed: Mutex<Vec<Submission>>,
    answer: Mutex<Option<Result<Filed, StoreUnavailable>>>,
}
impl ReportStore for Store {
    fn file(&self, submission: Submission) -> StoreFuture<'_> {
        self.filed.lock().unwrap().push(submission);
        let answer = self.answer.lock().unwrap().unwrap_or(Ok(Filed::Accepted));
        Box::pin(async move { answer })
    }
}
struct Roster(Result<Option<RoomSubject>, RosterUnavailable>);
impl RoomRoster for Roster {
    fn subject(
        &self,
        room: Uuid,
        reporter: Uuid,
        seat: u8,
    ) -> Result<Option<RoomSubject>, RosterUnavailable> {
        assert_eq!((room, reporter, seat), (ROOM, REPORTER, 2));
        self.0.clone()
    }
}
struct Gate(Result<Option<AccountRestriction>, GateUnavailable>);
impl SanctionGate for Gate {
    fn play_restriction(&self, account: Uuid) -> GateFuture<'_> {
        assert_eq!(account, REPORTER);
        let answer = self.0;
        Box::pin(async move { answer })
    }
}
struct Switch(AtomicBool);
impl ReportSwitch for Switch {
    fn accepting(&self) -> bool {
        self.0.load(Ordering::SeqCst)
    }
}

struct Setup {
    service: ReportService,
    store: Arc<Store>,
    switch: Arc<Switch>,
}
fn setup(
    roster: Result<Option<RoomSubject>, RosterUnavailable>,
    gate: Result<Option<AccountRestriction>, GateUnavailable>,
) -> Setup {
    let store = Arc::new(Store::default());
    let switch = Arc::new(Switch(AtomicBool::new(true)));
    Setup {
        service: ReportService::new(
            store.clone(),
            Arc::new(Roster(roster)),
            Arc::new(Gate(gate)),
            switch.clone(),
        ),
        store,
        switch,
    }
}
fn member(account: Uuid, host: bool) -> RoomSubject {
    RoomSubject {
        account,
        nickname: "Rude Name".into(),
        host,
        title: "Rude Room".into(),
    }
}
fn room(reason: RestrictionReason) -> ReportRequest {
    ReportRequest {
        target: ReportTarget::Room {
            room_id: ROOM,
            seat: 2,
        },
        reason,
    }
}
fn played(reason: RestrictionReason) -> ReportRequest {
    ReportRequest {
        target: ReportTarget::Match {
            match_id: MATCH,
            seat: 1,
        },
        reason,
    }
}
const SUSPENDED: AccountRestriction = AccountRestriction {
    kind: RestrictionKind::PlaySuspension,
    ends_at: Some(1_800_000_000),
    reason: RestrictionReason::AbusivePlay,
};

#[tokio::test]
async fn a_room_member_is_reported_with_the_text_members_saw() {
    let it = setup(Ok(Some(member(TARGET, true))), Ok(None));
    assert_eq!(
        it.service
            .file(REPORTER, room(RestrictionReason::OffensiveNickname))
            .await,
        Ok(())
    );
    assert_eq!(
        it.service
            .file(REPORTER, room(RestrictionReason::OffensiveRoomName))
            .await,
        Ok(())
    );
    assert_eq!(
        *it.store.filed.lock().unwrap(),
        [
            Submission::Room {
                reporter: REPORTER,
                room_id: ROOM,
                target: TARGET,
                reason: RestrictionReason::OffensiveNickname,
                text: "Rude Name".into(),
            },
            Submission::Room {
                reporter: REPORTER,
                room_id: ROOM,
                target: TARGET,
                reason: RestrictionReason::OffensiveRoomName,
                text: "Rude Room".into(),
            },
        ]
    );
}

#[tokio::test]
async fn a_match_is_left_to_the_store_which_owns_the_results() {
    let it = setup(Err(RosterUnavailable), Ok(None));
    for reason in [
        RestrictionReason::AbusivePlay,
        RestrictionReason::CheatingSuspected,
        RestrictionReason::OffensiveNickname,
    ] {
        assert_eq!(it.service.file(REPORTER, played(reason)).await, Ok(()));
    }
    assert_eq!(
        it.store.filed.lock().unwrap()[0],
        Submission::Match {
            reporter: REPORTER,
            match_id: MATCH,
            seat: 1,
            reason: RestrictionReason::AbusivePlay,
        }
    );
    for (answer, refusal) in [
        (Ok(Filed::NotFound), Refusal::NotFound),
        (Ok(Filed::LimitReached), Refusal::LimitReached),
        (Err(StoreUnavailable), Refusal::Unavailable),
    ] {
        *it.store.answer.lock().unwrap() = Some(answer);
        assert_eq!(
            it.service
                .file(REPORTER, played(RestrictionReason::AbusivePlay))
                .await,
            Err(refusal)
        );
    }
}

#[tokio::test]
async fn nobody_in_the_room_oneself_or_a_room_name_from_someone_not_hosting_is_not_found() {
    for (subject, reason) in [
        (None, RestrictionReason::OffensiveNickname),
        (
            Some(member(REPORTER, false)),
            RestrictionReason::OffensiveNickname,
        ),
        (
            Some(member(TARGET, false)),
            RestrictionReason::OffensiveRoomName,
        ),
    ] {
        let it = setup(Ok(subject), Ok(None));
        assert_eq!(
            it.service.file(REPORTER, room(reason)).await,
            Err(Refusal::NotFound)
        );
        assert!(it.store.filed.lock().unwrap().is_empty());
    }
    let it = setup(Err(RosterUnavailable), Ok(None));
    assert_eq!(
        it.service
            .file(REPORTER, room(RestrictionReason::OffensiveNickname))
            .await,
        Err(Refusal::Unavailable)
    );
}

#[tokio::test]
async fn a_switched_off_intake_and_a_suspended_reporter_store_nothing() {
    let it = setup(Ok(Some(member(TARGET, true))), Ok(Some(SUSPENDED)));
    it.switch.0.store(false, Ordering::SeqCst);
    assert_eq!(
        it.service
            .file(REPORTER, room(RestrictionReason::OffensiveNickname))
            .await,
        Err(Refusal::FeatureDisabled)
    );
    it.switch.0.store(true, Ordering::SeqCst);
    assert_eq!(
        it.service
            .file(REPORTER, played(RestrictionReason::AbusivePlay))
            .await,
        Err(Refusal::Restricted(SUSPENDED))
    );
    let unknown = setup(Ok(Some(member(TARGET, true))), Err(GateUnavailable));
    assert_eq!(
        unknown
            .service
            .file(REPORTER, played(RestrictionReason::AbusivePlay))
            .await,
        Err(Refusal::Unavailable)
    );
    assert!(it.store.filed.lock().unwrap().is_empty());
    assert!(unknown.store.filed.lock().unwrap().is_empty());
}
