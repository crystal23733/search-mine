use liar_core::{
    board::{Board, CellId},
    game::RuleEngine,
    rules::RulesSnapshot,
};
use liar_protocol::{
    game::{AckStatus, PublicAction},
    online::{OnlineInput, OnlinePayload},
};
use liar_server::{auth::AuthClock, online::*};
use std::sync::{
    Arc,
    atomic::{AtomicU64, AtomicUsize, Ordering},
};
use uuid::Uuid;

struct Clock(AtomicU64);
impl MatchClock for Clock {
    fn now_ms(&self) -> u64 {
        self.0.load(Ordering::SeqCst)
    }
}
impl AuthClock for Clock {
    fn now(&self) -> i64 {
        18000
    }
}
struct Results(AtomicUsize);
impl ResultRepository for Results {
    fn save(
        &self,
        _result: FinishedMatch,
    ) -> PortFuture<'_, Result<SaveResult, liar_protocol::online::OnlineError>> {
        Box::pin(async move {
            self.0.fetch_add(1, Ordering::SeqCst);
            Ok(SaveResult::Saved)
        })
    }
}
fn state(id: Uuid, accounts: [Option<Uuid>; 2]) -> MatchState {
    let mut rules = RulesSnapshot::bundled().rules;
    rules.width = 3;
    rules.height = 3;
    rules.mines = 2;
    let rules = RulesSnapshot::from_rules(rules).unwrap();
    let board = Board::from_mines(rules.rules.board_spec(), &[CellId(5), CellId(7)]).unwrap();
    MatchState::new(
        id,
        RuleEngine::new(board, rules, 0).unwrap(),
        accounts,
        [46; 8],
        0,
    )
    .unwrap()
}

async fn grace_view(
    connection: &mut MatchConnection,
    grace: Option<u32>,
) -> liar_protocol::game::GameView {
    tokio::time::timeout(std::time::Duration::from_secs(2), async {
        loop {
            let event = connection.next().await.unwrap();
            let view = match event.payload {
                OnlinePayload::Snapshot { view, .. }
                | OnlinePayload::Delta { view }
                | OnlinePayload::MatchEnd { view, .. } => view,
                _ => continue,
            };
            if view.phase != liar_protocol::game::GamePhase::Countdown
                && view.opponent.reconnect_ms == grace
            {
                break view;
            }
        }
    })
    .await
    .unwrap()
}

#[tokio::test]
async fn actor_publishes_peer_grace_and_resume_then_an_authoritative_forfeit_result_once() {
    let clock = Arc::new(Clock(AtomicU64::new(3000)));
    let results = Arc::new(Results(AtomicUsize::new(0)));
    let authority = AuthorityRegistry::new(2).unwrap();
    let registry = MatchRegistry::new(
        MatchLimits {
            matches: 1,
            mailbox: 16,
            outgoing: 16,
            proof_workers: 1,
        },
        clock.clone(),
        clock.clone(),
        authority.clone(),
        results.clone(),
    )
    .unwrap();
    let accounts = [Uuid::new_v4(), Uuid::new_v4()];
    let handle = registry
        .create(state(Uuid::new_v4(), accounts.map(Some)))
        .unwrap();
    let bind = |index: usize| {
        authority
            .bind(
                authority.generation().unwrap(),
                accounts[index],
                [index as u8 + 1; 32],
                20000,
                18000,
            )
            .unwrap()
    };
    let mut one = handle.connect(bind(0)).await.unwrap();
    let mut two = handle.connect(bind(1)).await.unwrap();
    grace_view(&mut one, None).await;
    grace_view(&mut two, None).await;
    clock.0.store(4000, Ordering::SeqCst);
    drop(one);
    let lost = grace_view(&mut two, Some(30000)).await;
    assert!(lost.result.is_none());
    clock.0.store(14000, Ordering::SeqCst);
    let mut resumed = handle.connect(bind(0)).await.unwrap();
    grace_view(&mut resumed, None).await;
    let restored = grace_view(&mut two, None).await;
    assert_eq!(restored.remaining_ms, 229000);
    assert!(restored.result.is_none());
    drop(resumed);
    grace_view(&mut two, Some(30000)).await;
    clock.0.store(44000, Ordering::SeqCst);
    let ended = grace_view(&mut two, None).await;
    let result = ended.result.unwrap();
    assert_eq!(result.reason, liar_protocol::game::PublicEndReason::Forfeit);
    assert_eq!(result.outcome, liar_protocol::game::Outcome::Win);
    assert!(result.completed);
    tokio::time::timeout(std::time::Duration::from_secs(2), async {
        while results.0.load(Ordering::SeqCst) == 0 {
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap();
    assert_eq!(results.0.load(Ordering::SeqCst), 1);
}
#[tokio::test]
async fn serialized_actor_applies_once_then_commits_one_deadline_result() {
    let clock = Arc::new(Clock(AtomicU64::new(0)));
    let results = Arc::new(Results(AtomicUsize::new(0)));
    let authority = AuthorityRegistry::new(2).unwrap();
    let registry = MatchRegistry::new(
        MatchLimits {
            matches: 1,
            mailbox: 16,
            outgoing: 16,
            proof_workers: 1,
        },
        clock.clone(),
        clock.clone(),
        authority.clone(),
        results.clone(),
    )
    .unwrap();
    let account = Uuid::new_v4();
    let id = Uuid::new_v4();
    let handle = registry
        .create(state(id, [Some(account), Some(Uuid::new_v4())]))
        .unwrap();
    let lease = authority
        .bind(
            authority.generation().unwrap(),
            account,
            [1; 32],
            20000,
            18000,
        )
        .unwrap();
    let mut connection = handle.connect(lease).await.unwrap();
    let initial = connection.next().await.unwrap();
    let OnlinePayload::Snapshot {
        session_epoch,
        view,
        ..
    } = initial.payload
    else {
        panic!("initial snapshot")
    };
    assert_eq!(view.own.gauge, 0);
    clock.0.store(3000, Ordering::SeqCst);
    let command = OnlineInput {
        v: 1,
        match_id: id.to_string(),
        command_id: Uuid::new_v4().to_string(),
        client_seq: 1,
        session_epoch,
        known_revision: 0,
        action: PublicAction::Open { cell: 8 },
    };
    connection.send(command.clone()).unwrap();
    let ack = tokio::time::timeout(std::time::Duration::from_secs(2), async {
        loop {
            let event = connection.next().await.unwrap();
            if matches!(event.payload, OnlinePayload::Ack { .. }) {
                break event;
            }
        }
    })
    .await
    .unwrap();
    assert!(matches!(
        ack.payload,
        OnlinePayload::Ack {
            status: AckStatus::Applied,
            duplicate: false,
            ..
        }
    ));
    let change = connection.next().await.unwrap();
    let OnlinePayload::Delta { view } = change.payload else {
        panic!("public update")
    };
    assert_eq!(view.own.gauge, 1);
    connection.send(command).unwrap();
    assert!(matches!(
        connection.next().await.unwrap().payload,
        OnlinePayload::Ack {
            duplicate: true,
            ..
        }
    ));
    clock.0.store(243000, Ordering::SeqCst);
    tokio::time::timeout(std::time::Duration::from_secs(2), async {
        loop {
            if matches!(
                connection.next().await.unwrap().payload,
                OnlinePayload::MatchEnd {
                    recording: liar_protocol::online::RecordingStatus::Saved,
                    ..
                }
            ) {
                break;
            }
        }
    })
    .await
    .unwrap();
    assert_eq!(results.0.load(Ordering::SeqCst), 1);
}
#[tokio::test]
async fn refuses_capacity_and_duplicate_account_ownership() {
    let clock = Arc::new(Clock(AtomicU64::new(0)));
    let authority = AuthorityRegistry::new(2).unwrap();
    let registry = MatchRegistry::new(
        MatchLimits {
            matches: 1,
            mailbox: 4,
            outgoing: 4,
            proof_workers: 1,
        },
        clock.clone(),
        clock,
        authority,
        Arc::new(Results(AtomicUsize::new(0))),
    )
    .unwrap();
    let accounts = [Some(Uuid::new_v4()), Some(Uuid::new_v4())];
    let _handle = registry.create(state(Uuid::new_v4(), accounts)).unwrap();
    assert!(registry.create(state(Uuid::new_v4(), accounts)).is_err());
    assert!(
        registry
            .create(state(Uuid::new_v4(), [Some(Uuid::new_v4()), None]))
            .is_err()
    );
}
struct FailingResults(AtomicUsize);
impl ResultRepository for FailingResults {
    fn save(
        &self,
        _: FinishedMatch,
    ) -> PortFuture<'_, Result<SaveResult, liar_protocol::online::OnlineError>> {
        Box::pin(async {
            self.0.fetch_add(1, Ordering::SeqCst);
            Err(liar_protocol::online::OnlineError::Unavailable)
        })
    }
}
#[tokio::test]
async fn failed_storage_is_reported_after_bounded_retries_and_capacity_is_released() {
    let clock = Arc::new(Clock(AtomicU64::new(0)));
    let results = Arc::new(FailingResults(AtomicUsize::new(0)));
    let authority = AuthorityRegistry::new(2).unwrap();
    let registry = MatchRegistry::new(
        MatchLimits {
            matches: 1,
            mailbox: 4,
            outgoing: 16,
            proof_workers: 1,
        },
        clock.clone(),
        clock.clone(),
        authority.clone(),
        results.clone(),
    )
    .unwrap();
    let account = Uuid::new_v4();
    let id = Uuid::new_v4();
    let handle = registry.create(state(id, [Some(account), None])).unwrap();
    let lease = authority
        .bind(
            authority.generation().unwrap(),
            account,
            [1; 32],
            20000,
            18000,
        )
        .unwrap();
    let mut connection = handle.connect(lease).await.unwrap();
    connection.next().await.unwrap();
    clock.0.store(243000, Ordering::SeqCst);
    tokio::time::timeout(std::time::Duration::from_secs(2), async {
        loop {
            if matches!(
                connection.next().await.unwrap().payload,
                OnlinePayload::MatchEnd {
                    recording: liar_protocol::online::RecordingStatus::Failed,
                    ..
                }
            ) {
                break;
            }
        }
    })
    .await
    .unwrap();
    assert_eq!(results.0.load(Ordering::SeqCst), 3);
    assert!(registry.for_account(account).is_err());
    clock.0.store(273000, Ordering::SeqCst);
    tokio::time::timeout(std::time::Duration::from_secs(2), async {
        while registry.by_id(id).is_ok() {
            tokio::time::sleep(std::time::Duration::from_millis(5)).await;
        }
    })
    .await
    .unwrap();
    assert!(*connection.authority().revoked().borrow());
    let next = state(Uuid::new_v4(), [Some(account), None]);
    assert!(registry.create(next).is_ok());
    assert!(
        connection
            .reject(liar_protocol::online::OnlineError::Malformed)
            .is_err()
    );
}
#[tokio::test]
async fn slow_consumer_is_retired_without_blocking_the_other_seat() {
    let clock = Arc::new(Clock(AtomicU64::new(0)));
    let authority = AuthorityRegistry::new(2).unwrap();
    let registry = MatchRegistry::new(
        MatchLimits {
            matches: 1,
            mailbox: 16,
            outgoing: 4,
            proof_workers: 1,
        },
        clock.clone(),
        clock.clone(),
        authority.clone(),
        Arc::new(Results(AtomicUsize::new(0))),
    )
    .unwrap();
    let accounts = [Uuid::new_v4(), Uuid::new_v4()];
    let handle = registry
        .create(state(Uuid::new_v4(), accounts.map(Some)))
        .unwrap();
    let first = authority
        .bind(
            authority.generation().unwrap(),
            accounts[0],
            [1; 32],
            20000,
            18000,
        )
        .unwrap();
    let second = authority
        .bind(
            authority.generation().unwrap(),
            accounts[1],
            [2; 32],
            20000,
            18000,
        )
        .unwrap();
    let first = handle.connect(first).await.unwrap();
    let mut second = handle.connect(second).await.unwrap();
    second.next().await.unwrap();
    clock.0.store(3000, Ordering::SeqCst);
    tokio::time::timeout(std::time::Duration::from_secs(2), async {
        loop {
            if matches!(
                second.next().await.unwrap().payload,
                OnlinePayload::Delta { .. }
            ) {
                break;
            }
        }
    })
    .await
    .unwrap();
    let mut revoked = first.authority().revoked();
    for _ in 0..4 {
        first
            .reject(liar_protocol::online::OnlineError::Malformed)
            .unwrap();
    }
    tokio::time::timeout(std::time::Duration::from_secs(2), revoked.changed())
        .await
        .unwrap()
        .unwrap();
    assert!(*revoked.borrow());
    second
        .reject(liar_protocol::online::OnlineError::Malformed)
        .unwrap();
    tokio::time::timeout(std::time::Duration::from_secs(2), async {
        loop {
            match second.next().await.unwrap().payload {
                OnlinePayload::Delta { view } => {
                    assert_eq!(view.opponent.reconnect_ms, Some(30000))
                }
                OnlinePayload::Error {
                    code: liar_protocol::online::OnlineError::Malformed,
                } => break,
                _ => panic!("Unexpected public event"),
            }
        }
    })
    .await
    .unwrap();
    assert!(!*second.authority().revoked().borrow());
}

struct HeldResults {
    gate: tokio::sync::Semaphore,
    entered: AtomicUsize,
    fail: bool,
}
impl ResultRepository for HeldResults {
    fn save(
        &self,
        _result: FinishedMatch,
    ) -> PortFuture<'_, Result<SaveResult, liar_protocol::online::OnlineError>> {
        Box::pin(async move {
            self.entered.fetch_add(1, Ordering::SeqCst);
            let permit = self.gate.acquire().await.unwrap();
            permit.forget();
            if self.fail {
                Err(liar_protocol::online::OnlineError::Unavailable)
            } else {
                Ok(SaveResult::Saved)
            }
        })
    }
}

#[tokio::test]
async fn draining_preserves_actor_input_reconnect_and_waits_for_observed_result_success() {
    for fail in [false, true] {
        let clock = Arc::new(Clock(AtomicU64::new(3000)));
        let results = Arc::new(HeldResults {
            gate: tokio::sync::Semaphore::new(0),
            entered: AtomicUsize::new(0),
            fail,
        });
        let authorities = AuthorityRegistry::new(4).unwrap();
        let registry = MatchRegistry::new(
            MatchLimits {
                matches: 2,
                mailbox: 16,
                outgoing: 32,
                proof_workers: 1,
            },
            clock.clone(),
            clock.clone(),
            authorities.clone(),
            results.clone(),
        )
        .unwrap();
        assert!(registry.drained().is_err());
        let accounts = [Uuid::new_v4(), Uuid::new_v4()];
        let id = Uuid::new_v4();
        let handle = registry.create(state(id, accounts.map(Some))).unwrap();
        registry.begin_drain().unwrap();
        registry.begin_drain().unwrap();
        assert!(!registry.drained().unwrap());
        assert!(matches!(
            registry.create(state(Uuid::new_v4(), [Some(Uuid::new_v4()), None])),
            Err(liar_protocol::online::OnlineError::Unavailable)
        ));
        let bind = || {
            authorities
                .bind(
                    authorities.generation().unwrap(),
                    accounts[0],
                    [1; 32],
                    20000,
                    18000,
                )
                .unwrap()
        };
        let mut connection = handle.connect(bind()).await.unwrap();
        connection.next().await.unwrap();
        let command = OnlineInput {
            v: 1,
            match_id: id.to_string(),
            command_id: Uuid::new_v4().to_string(),
            client_seq: 1,
            session_epoch: connection.epoch(),
            known_revision: 0,
            action: PublicAction::Open { cell: 8 },
        };
        connection.send(command).unwrap();
        tokio::time::timeout(std::time::Duration::from_secs(2), async {
            loop {
                if matches!(
                    connection.next().await.unwrap().payload,
                    OnlinePayload::Ack {
                        status: AckStatus::Applied,
                        ..
                    }
                ) {
                    break;
                }
            }
        })
        .await
        .unwrap();
        drop(connection);
        let mut resumed = handle.connect(bind()).await.unwrap();
        assert!(matches!(
            resumed.next().await.unwrap().payload,
            OnlinePayload::Snapshot {
                last_client_seq: 1,
                ..
            }
        ));
        clock.0.store(243000, Ordering::SeqCst);
        tokio::time::timeout(std::time::Duration::from_secs(2), async {
            while results.entered.load(Ordering::SeqCst) == 0 {
                tokio::task::yield_now().await;
            }
        })
        .await
        .unwrap();
        assert!(matches!(
            registry.for_account(accounts[0]),
            Err(liar_protocol::online::OnlineError::NotMatched)
        ));
        assert!(
            !registry.drained().unwrap(),
            "Releasing account occupancy does not mean result persistence has finished"
        );
        results.gate.add_permits(3);
        let expected = if fail {
            liar_protocol::online::RecordingStatus::Failed
        } else {
            liar_protocol::online::RecordingStatus::Saved
        };
        tokio::time::timeout(std::time::Duration::from_secs(2),async {
            loop {if matches!(resumed.next().await.unwrap().payload,OnlinePayload::MatchEnd{recording,..} if recording==expected){break;}}
            while matches!(registry.drained(),Ok(false)) {tokio::task::yield_now().await;}
        }).await.unwrap();
        if fail {
            assert!(registry.drained().is_err());
        } else {
            assert!(registry.drained().unwrap());
        }
        assert!(
            registry.by_id(id).is_ok(),
            "The result delivery TTL need not expire before drain completes"
        );
    }
}

/// Waits until the operators' page shows what `check` expects; it never asks the actor.
async fn live_seats(
    registry: &MatchRegistry,
    check: impl Fn(&[liar_ops_protocol::live::LiveSeat]) -> bool,
) -> Vec<liar_ops_protocol::live::LiveSeat> {
    tokio::time::timeout(std::time::Duration::from_secs(2), async {
        loop {
            let page = registry.live_matches(None).unwrap();
            let seats = page.matches[0].seats.clone();
            if check(&seats) {
                break seats;
            }
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap()
}

#[tokio::test]
async fn operators_see_each_seat_exactly_as_its_opponent_does() {
    use liar_ops_protocol::live::SeatConnection::{Connected, Reconnecting};
    let clock = Arc::new(Clock(AtomicU64::new(3000)));
    let authority = AuthorityRegistry::new(2).unwrap();
    let registry = MatchRegistry::new(
        MatchLimits {
            matches: 1,
            mailbox: 16,
            outgoing: 16,
            proof_workers: 1,
        },
        clock.clone(),
        clock.clone(),
        authority.clone(),
        Arc::new(Results(AtomicUsize::new(0))),
    )
    .unwrap();
    let accounts = [Uuid::new_v4(), Uuid::new_v4()];
    let id = Uuid::new_v4();
    let handle = registry.create(state(id, accounts.map(Some))).unwrap();
    // The handle holds a summary from the start: a page never waits for the first event.
    let first = registry.live_matches(None).unwrap().matches.remove(0);
    assert_eq!(first.safe_cells, Some(7));
    assert_eq!(first.seats.len(), 2);
    assert!(first.seats.iter().all(|seat| seat.connection == Connected));
    let bind = |index: usize| {
        authority
            .bind(
                authority.generation().unwrap(),
                accounts[index],
                [index as u8 + 1; 32],
                20000,
                18000,
            )
            .unwrap()
    };
    let mut one = handle.connect(bind(0)).await.unwrap();
    let mut two = handle.connect(bind(1)).await.unwrap();
    let seen_by_two = grace_view(&mut two, None).await;
    let epoch = loop {
        if let OnlinePayload::Snapshot { session_epoch, .. } = one.next().await.unwrap().payload {
            break session_epoch;
        }
    };
    one.send(OnlineInput {
        v: 1,
        match_id: id.to_string(),
        command_id: Uuid::new_v4().to_string(),
        client_seq: 1,
        session_epoch: epoch,
        known_revision: 0,
        action: PublicAction::Open { cell: 8 },
    })
    .unwrap();
    let opened = tokio::time::timeout(std::time::Duration::from_secs(2), async {
        loop {
            let view = grace_view(&mut two, None).await;
            if view.opponent.opened_safe > seen_by_two.opponent.opened_safe {
                break view;
            }
        }
    })
    .await
    .unwrap();
    let seats = live_seats(&registry, |seats| {
        seats[0].opened_safe == opened.opponent.opened_safe
    })
    .await;
    assert_eq!(
        seats[1].opened_safe,
        seen_by_two
            .own
            .cells
            .iter()
            .filter(|c| c.state == liar_protocol::game::CellState::Safe)
            .count() as u16
    );

    clock.0.store(4000, Ordering::SeqCst);
    drop(one);
    let lost = grace_view(&mut two, Some(30000)).await;
    let seats = live_seats(&registry, |seats| seats[0].connection == Reconnecting).await;
    assert_eq!(seats[0].opened_safe, lost.opponent.opened_safe);
    assert_eq!(seats[1].connection, Connected);
    let mut resumed = handle.connect(bind(0)).await.unwrap();
    grace_view(&mut resumed, None).await;
    live_seats(&registry, |seats| seats[0].connection == Connected).await;
}

#[derive(Default)]
struct Kept(std::sync::Mutex<Vec<FinishedMatch>>);
impl ResultRepository for Kept {
    fn save(
        &self,
        result: FinishedMatch,
    ) -> PortFuture<'_, Result<SaveResult, liar_protocol::online::OnlineError>> {
        self.0.lock().unwrap().push(result);
        Box::pin(async { Ok(SaveResult::Saved) })
    }
}

#[tokio::test]
async fn an_operator_void_ends_a_running_match_once_and_leaves_an_ended_one_as_it_was() {
    use liar_protocol::game::{GamePhase, Outcome, PublicEndReason};
    let clock = Arc::new(Clock(AtomicU64::new(3000)));
    let results = Arc::new(Kept::default());
    let authority = AuthorityRegistry::new(4).unwrap();
    let registry = MatchRegistry::new(
        MatchLimits {
            matches: 2,
            mailbox: 16,
            outgoing: 16,
            proof_workers: 1,
        },
        clock.clone(),
        clock.clone(),
        authority.clone(),
        results.clone(),
    )
    .unwrap();
    let accounts = [Uuid::new_v4(), Uuid::new_v4()];
    let id = Uuid::new_v4();
    let handle = registry.create(state(id, accounts.map(Some))).unwrap();
    let bind = |index: usize| {
        authority
            .bind(
                authority.generation().unwrap(),
                accounts[index],
                [index as u8 + 1; 32],
                20000,
                18000,
            )
            .unwrap()
    };
    let mut one = handle.connect(bind(0)).await.unwrap();
    let mut two = handle.connect(bind(1)).await.unwrap();
    grace_view(&mut one, None).await;
    grace_view(&mut two, None).await;
    clock.0.store(4000, Ordering::SeqCst);
    assert_eq!(registry.void(id).await, Ok(Some(VoidOutcome::Voided)));
    for connection in [&mut one, &mut two] {
        let ended = tokio::time::timeout(std::time::Duration::from_secs(2), async {
            loop {
                if let OnlinePayload::MatchEnd { view, .. } =
                    connection.next().await.unwrap().payload
                {
                    break view;
                }
            }
        })
        .await
        .unwrap();
        assert_eq!(ended.phase, GamePhase::Aborted);
        let result = ended.result.unwrap();
        assert_eq!(
            (result.reason, result.outcome, result.completed),
            (PublicEndReason::OperatorVoid, Outcome::Abort, false)
        );
    }
    assert_eq!(
        registry.void(id).await,
        Ok(Some(VoidOutcome::AlreadyEnded { by_operator: true }))
    );
    tokio::time::timeout(std::time::Duration::from_secs(2), async {
        while results.0.lock().unwrap().is_empty() {
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap();
    let saved = results.0.lock().unwrap().clone();
    assert_eq!(saved.len(), 1);
    assert_eq!(saved[0].reason, PublicEndReason::OperatorVoid);
    assert_eq!(saved[0].ended_ms, 4000);
    assert!(
        saved[0]
            .players
            .iter()
            .all(|player| player.outcome == Outcome::Abort)
    );
    assert_eq!(registry.void(Uuid::new_v4()).await, Ok(None));
    // The command port answers the same, and a match it does not hold is left to the store.
    {
        use liar_server::operations::{MatchOperations, VoidTarget};
        let port: &dyn MatchOperations = registry.as_ref();
        assert_eq!(
            port.void(id).await,
            Ok(VoidTarget::Ended { by_operator: true })
        );
        assert_eq!(port.void(Uuid::new_v4()).await, Ok(VoidTarget::Missing));
    }

    // A match that ran out of time before the void stays as it ended.
    let late = Uuid::new_v4();
    registry
        .create(state(late, [Some(Uuid::new_v4()), None]))
        .unwrap();
    clock.0.store(400_000, Ordering::SeqCst);
    assert_eq!(
        registry.void(late).await,
        Ok(Some(VoidOutcome::AlreadyEnded { by_operator: false }))
    );
    let port: &dyn liar_server::operations::MatchOperations = registry.as_ref();
    assert_eq!(
        port.void(late).await,
        Ok(liar_server::operations::VoidTarget::Ended { by_operator: false })
    );
}
