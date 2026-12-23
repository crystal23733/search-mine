use liar_core::{
    board::{Board, CellId},
    game::multiplayer::PreparedRace,
    random::SeededRng,
    rules::RulesSnapshot,
};
use liar_protocol::{
    game::{GamePhase, PublicAction},
    online::{OnlineError, RecordingStatus},
    rounds::{RoundInput, RoundPayload},
};
use liar_server::{
    auth::{AuthClock, Nickname},
    lobby::LobbyAuthentication,
    online::*,
    rooms::RoundKey,
};
use std::{
    sync::{
        Arc, Mutex,
        atomic::{AtomicU64, Ordering},
    },
    time::Duration,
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

#[derive(Default)]
struct Stored {
    starts: Mutex<Vec<Uuid>>,
    saved: Mutex<Vec<FinishedRace>>,
    discarded: Mutex<Vec<Uuid>>,
}
impl ResultRepository for Stored {
    fn save(&self, _: FinishedMatch) -> PortFuture<'_, Result<SaveResult, OnlineError>> {
        Box::pin(async { Ok(SaveResult::Saved) })
    }
}
impl AdmissionJournal for Stored {
    fn fail_closed(&self) {}
    fn register(&self, _: ActiveMatch) -> PortFuture<'_, Result<SaveResult, OnlineError>> {
        Box::pin(async { Ok(SaveResult::Saved) })
    }
    fn discard(&self, id: Uuid) -> PortFuture<'_, Result<(), OnlineError>> {
        self.discarded.lock().unwrap().push(id);
        Box::pin(async { Ok(()) })
    }
    fn start_race(&self, id: Uuid) -> PortFuture<'_, Result<SaveResult, OnlineError>> {
        self.starts.lock().unwrap().push(id);
        Box::pin(async { Ok(SaveResult::Saved) })
    }
    fn save_race(&self, race: FinishedRace) -> PortFuture<'_, Result<SaveResult, OnlineError>> {
        self.saved.lock().unwrap().push(race);
        Box::pin(async { Ok(SaveResult::Saved) })
    }
}

struct Room;
impl RoundLifecycle for Room {
    fn contains(&self, _: RoundKey, _: Uuid) -> bool {
        true
    }
    fn begin(&self, _: RoundKey, _: u64, _: &[ConnectionAuthority]) -> bool {
        true
    }
    fn complete(&self, _: RoundKey, _: u64, _: Option<liar_protocol::rooms::RoomResultSummary>) {}
}

struct Race {
    clock: Arc<Clock>,
    writer: Arc<Stored>,
    registry: Arc<MatchRegistry>,
    round: RoundHandle,
    connections: Vec<RoundConnection>,
    accounts: [Uuid; 4],
    key: RoundKey,
}

/// Four seats admitted and connected, waiting for the start at 3000 ms.
async fn four_player_race(lifecycle: Arc<dyn RoundLifecycle>) -> Race {
    let clock = Arc::new(Clock(AtomicU64::new(0)));
    let writer = Arc::new(Stored::default());
    let sockets = AuthorityRegistry::new(8).unwrap();
    let lobby = AuthorityRegistry::new(8).unwrap();
    let registry = MatchRegistry::new(
        MatchLimits {
            matches: 1,
            mailbox: 16,
            outgoing: 16,
            proof_workers: 1,
        },
        clock.clone(),
        clock.clone(),
        sockets.clone(),
        writer.clone(),
    )
    .unwrap();
    let accounts = [(); 4].map(|()| Uuid::new_v4());
    let leases = accounts
        .iter()
        .enumerate()
        .map(|(seat, &account)| {
            lobby
                .bind_shared(0, account, [(seat + 1) as u8; 32], 20000, 18000)
                .unwrap()
        })
        .collect();
    let key = RoundKey {
        room_id: Uuid::new_v4(),
        round_id: Uuid::new_v4(),
        generation: 1,
    };
    let mut rules = RulesSnapshot::bundled().rules;
    rules.width = 3;
    rules.height = 3;
    rules.mines = 2;
    let rules = RulesSnapshot::from_rules(rules).unwrap();
    let board = Board::from_mines(rules.rules.board_spec(), &[CellId(5), CellId(7)]).unwrap();
    let game = PreparedRace::prepare(board, rules, 4)
        .unwrap()
        .start(0, SeededRng::new(11))
        .unwrap();
    let players = accounts
        .iter()
        .enumerate()
        .map(|(seat, &account)| RoundParticipant {
            account,
            nickname: Nickname::parse(&format!("Player {seat}")).unwrap(),
        })
        .collect();
    let state = RoundState::new(key, game, [2; 8], players).unwrap();
    let slots = ConnectionSlots::new(4).unwrap();
    let reservation = registry
        .reserve_race(key.round_id, &accounts, &slots)
        .unwrap();
    let round = registry
        .admit_round(
            reservation,
            state,
            RoundAdmission {
                authentication: LobbyAuthentication {
                    authorities: lobby,
                    clock: clock.clone(),
                },
                leases,
                lifecycle,
                journal: writer.clone(),
            },
        )
        .unwrap();
    let mut connections = Vec::new();
    for (seat, &account) in accounts.iter().enumerate() {
        let authority = sockets
            .bind(0, account, [(seat + 1) as u8; 32], 20000, 18000)
            .unwrap();
        let mut connection = round.connect(authority).await.unwrap();
        let event = connection.next().await.unwrap();
        assert!(
            matches!(event.payload, RoundPayload::Awaiting { own_seat, .. } if usize::from(own_seat) == seat)
        );
        connections.push(connection);
    }
    Race {
        clock,
        writer,
        registry,
        round,
        connections,
        accounts,
        key,
    }
}

#[tokio::test]
async fn race_actor_starts_after_all_four_initial_sockets_and_saves_the_first_clear_once() {
    let Race {
        clock,
        writer,
        registry,
        round: _round,
        mut connections,
        accounts,
        key,
    } = four_player_race(Arc::new(Room)).await;
    assert!(writer.starts.lock().unwrap().is_empty());
    clock.0.store(3000, Ordering::SeqCst);
    let winner = &mut connections[3];
    tokio::time::timeout(Duration::from_secs(2), async {
        while let Some(event) = winner.next().await {
            if matches!(event.payload, RoundPayload::Delta { view } if view.phase == GamePhase::Playing) { return; }
        }
        panic!("Round closed before all four could start");
    }).await.unwrap();
    assert_eq!(*writer.starts.lock().unwrap(), vec![key.round_id]);
    registry.begin_drain().unwrap();
    assert!(!registry.drained().unwrap());
    let open = |socket: &RoundConnection, seq, cell| {
        socket
            .send(RoundInput {
                v: 2,
                round_id: key.round_id.to_string(),
                command_id: Uuid::new_v4().to_string(),
                client_seq: seq,
                session_epoch: socket.epoch(),
                known_revision: 0,
                action: PublicAction::Open { cell },
            })
            .unwrap();
    };
    for seat in [0, 3] {
        for (seq, cell) in [(1, 8), (2, 2)] {
            open(&connections[seat], seq, cell);
        }
    }
    // Both final moves have the same server ingress time but enter in reverse seat order.
    open(&connections[3], 3, 6);
    open(&connections[0], 3, 6);
    let observer = &mut connections[3];
    let end = tokio::time::timeout(Duration::from_secs(2), async {
        loop {
            if let RoundPayload::End {
                view,
                recording: RecordingStatus::Saved,
            } = observer.next().await.unwrap().payload
            {
                return view.result.unwrap();
            }
        }
    })
    .await
    .unwrap();
    assert_eq!(end.winner, Some(0));
    tokio::time::timeout(Duration::from_secs(2), async {
        while !registry.drained().unwrap() {
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap();
    let saved = writer.saved.lock().unwrap();
    assert_eq!(saved.len(), 1);
    assert_eq!(saved[0].players[0].account, accounts[0]);
    assert_eq!(saved[0].players[0].rank, Some(1));
}

/// A room whose members can leave during the round.
#[derive(Default)]
struct LeavingRoom(Mutex<Vec<Uuid>>);
impl RoundLifecycle for LeavingRoom {
    fn contains(&self, _: RoundKey, account: Uuid) -> bool {
        !self.0.lock().unwrap().contains(&account)
    }
    fn begin(&self, _: RoundKey, _: u64, _: &[ConnectionAuthority]) -> bool {
        true
    }
    fn complete(&self, _: RoundKey, _: u64, _: Option<liar_protocol::rooms::RoomResultSummary>) {}
}

#[tokio::test]
async fn operators_see_every_seat_of_a_race_as_the_other_seats_do() {
    use liar_ops_protocol::live::{
        LiveSeat,
        SeatConnection::{Connected, Left, Reconnecting},
    };
    let room = Arc::new(LeavingRoom::default());
    let Race {
        clock,
        registry,
        mut connections,
        accounts,
        ..
    } = four_player_race(room.clone()).await;
    let seats = |registry: &MatchRegistry| registry.live_matches(None).unwrap().matches[0].clone();
    let waiting = seats(&registry);
    assert_eq!(waiting.safe_cells, Some(7));
    assert_eq!(waiting.seats.len(), 4);
    assert!(
        waiting
            .seats
            .iter()
            .all(|seat| seat.connection == Connected)
    );
    clock.0.store(3000, Ordering::SeqCst);
    let mut playing = None;
    let observer = &mut connections[3];
    tokio::time::timeout(Duration::from_secs(2), async {
        while let Some(event) = observer.next().await {
            if let RoundPayload::Delta { view } = event.payload
                && view.phase == GamePhase::Playing
            {
                playing = Some(view);
                return;
            }
        }
    })
    .await
    .unwrap();
    let shown = |view: &liar_protocol::rounds::RoundView, seat: u8| {
        let opponent = view.opponents.iter().find(|o| o.seat == seat).unwrap();
        LiveSeat {
            opened_safe: opponent.progress.opened_safe,
            connection: if opponent.forfeited {
                Left
            } else if opponent.progress.reconnect_ms.is_some() {
                Reconnecting
            } else {
                Connected
            },
        }
    };
    let playing = playing.unwrap();
    assert_eq!(
        seats(&registry).seats[..3],
        [0, 1, 2].map(|seat| shown(&playing, seat))
    );

    // Seat 1 loses its socket and seat 2 leaves the room; seat 3 is told both.
    clock.0.store(4000, Ordering::SeqCst);
    connections.remove(1);
    room.0.lock().unwrap().push(accounts[2]);
    let observer = &mut connections[2];
    let told = tokio::time::timeout(Duration::from_secs(2), async {
        loop {
            if let RoundPayload::Delta { view } = observer.next().await.unwrap().payload
                && shown(&view, 1).connection == Reconnecting
                && shown(&view, 2).connection == Left
            {
                return view;
            }
        }
    })
    .await
    .unwrap();
    tokio::time::timeout(Duration::from_secs(2), async {
        while seats(&registry).seats[1..3] != [1, 2].map(|seat| shown(&told, seat)) {
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap();
}

#[tokio::test]
async fn an_operator_void_ends_a_playing_round_for_every_seat_without_places() {
    let Race {
        clock,
        writer,
        registry,
        round: _round,
        mut connections,
        key,
        ..
    } = four_player_race(Arc::new(Room)).await;
    clock.0.store(3000, Ordering::SeqCst);
    let first = &mut connections[0];
    tokio::time::timeout(Duration::from_secs(2), async {
        while let Some(event) = first.next().await {
            if matches!(event.payload, RoundPayload::Delta { view } if view.phase == GamePhase::Playing) { return; }
        }
        panic!("Round closed before it started");
    }).await.unwrap();
    clock.0.store(5000, Ordering::SeqCst);
    assert_eq!(
        registry.void(key.round_id).await,
        Ok(Some(VoidOutcome::Voided))
    );
    for connection in &mut connections {
        let result = tokio::time::timeout(Duration::from_secs(2), async {
            loop {
                if let RoundPayload::End { view, .. } = connection.next().await.unwrap().payload {
                    assert_eq!(view.phase, GamePhase::Aborted);
                    return view.result.unwrap();
                }
            }
        })
        .await
        .unwrap();
        assert_eq!(
            result.reason,
            liar_protocol::game::PublicEndReason::OperatorVoid
        );
        assert_eq!(result.winner, None);
        assert!(result.standings.iter().all(|entry| entry.rank.is_none()));
    }
    tokio::time::timeout(Duration::from_secs(2), async {
        while writer.saved.lock().unwrap().is_empty() {
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap();
    let saved = writer.saved.lock().unwrap().clone();
    assert_eq!(saved.len(), 1);
    assert_eq!(
        saved[0].reason,
        liar_protocol::game::PublicEndReason::OperatorVoid
    );
    assert!(saved[0].players.iter().all(|player| player.rank.is_none()));
    // Once the round is gone from memory, the store answers from the saved result.
    tokio::time::timeout(Duration::from_secs(2), async {
        while registry.void(key.round_id).await != Ok(None) {
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap();
}

#[tokio::test]
async fn a_round_voided_before_its_start_is_discarded_like_a_cancel() {
    let Race {
        clock,
        writer,
        registry,
        round: _round,
        mut connections,
        key,
        ..
    } = four_player_race(Arc::new(Room)).await;
    clock.0.store(1000, Ordering::SeqCst);
    assert_eq!(
        registry.void(key.round_id).await,
        Ok(Some(VoidOutcome::Voided))
    );
    let connection = &mut connections[2];
    let result = tokio::time::timeout(Duration::from_secs(2), async {
        loop {
            if let RoundPayload::End { view, .. } = connection.next().await.unwrap().payload {
                return view.result.unwrap();
            }
        }
    })
    .await
    .unwrap();
    assert_eq!(
        result.reason,
        liar_protocol::game::PublicEndReason::OperatorVoid
    );
    tokio::time::timeout(Duration::from_secs(2), async {
        while writer.discarded.lock().unwrap().is_empty() {
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap();
    assert_eq!(*writer.discarded.lock().unwrap(), vec![key.round_id]);
    assert!(writer.starts.lock().unwrap().is_empty());
    assert!(writer.saved.lock().unwrap().is_empty());
}
