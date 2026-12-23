use super::{
    runtime::{Event, HandleInner, Ingress, enqueue_weak},
    *,
};
use crate::auth::AuthClock;
use liar_core::game::Seat;
use liar_ops_protocol::live::LiveSeat;
use liar_protocol::{
    game::{AckStatus, PROTOCOL_VERSION, PublicAction},
    online::{OnlineError, OnlineEvent, OnlinePayload, RecordingStatus},
};
use std::{
    sync::{Arc, Weak},
    time::Duration,
};
use tokio::sync::{OwnedSemaphorePermit, Semaphore, mpsc, oneshot};
use uuid::Uuid;

struct Sink {
    authority: ConnectionAuthority,
    epoch: u32,
    outgoing: mpsc::Sender<OnlineEvent>,
}
struct Work {
    token: Uuid,
    started: u64,
}
struct InitialAdmission {
    deadline: u64,
    admission: MatchAdmission,
}
struct Actor {
    state: MatchState,
    handle: Weak<HandleInner>,
    owner: Weak<MatchRegistry>,
    authorities: Arc<AuthorityRegistry>,
    auth_clock: Arc<dyn AuthClock>,
    proofs: Arc<Semaphore>,
    results: Arc<dyn ResultRepository>,
    sinks: [Option<Sink>; 2],
    delayed_disconnect: [Option<(u32, u64)>; 2],
    sequences: [u32; 2],
    work: [Option<Work>; 2],
    dirty: [bool; 2],
    recording: Option<RecordingStatus>,
    finished_at: Option<u64>,
    stored: Option<oneshot::Receiver<Result<SaveResult, OnlineError>>>,
    bot: Option<super::bot::BotDriver>,
    initial: Option<InitialAdmission>,
    /// The summary last written to the handle for operators.
    shared: [LiveSeat; 2],
}
pub(super) fn spawn(
    state: MatchState,
    mut receiver: mpsc::Receiver<Ingress>,
    handle: Weak<HandleInner>,
    registry: &Arc<MatchRegistry>,
    permit: OwnedSemaphorePermit,
    bot: Option<super::bot::BotDriver>,
    admission: Option<MatchAdmission>,
) {
    let ticker = handle.clone();
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(Duration::from_millis(20));
        interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            interval.tick().await;
            let Some(handle) = ticker.upgrade() else {
                break;
            };
            if handle.tx_closed() {
                break;
            }
            let _ = handle.enqueue(Event::Tick);
        }
    });
    let initial = admission.map(|admission| InitialAdmission {
        deadline: state.start_deadline(),
        admission,
    });
    let shared = state.live_seats();
    let mut actor = Actor {
        state,
        handle,
        owner: Arc::downgrade(registry),
        authorities: registry.authorities.clone(),
        auth_clock: registry.auth_clock.clone(),
        proofs: registry.proofs.clone(),
        results: registry.results.clone(),
        sinks: [None, None],
        delayed_disconnect: [None, None],
        sequences: [0; 2],
        work: [None, None],
        dirty: [false; 2],
        recording: None,
        finished_at: None,
        stored: None,
        bot,
        initial,
        shared,
    };
    tokio::spawn(async move {
        let _permit = permit;
        while let Some(ingress) = receiver.recv().await {
            let at = ingress.at;
            actor.process(ingress);
            actor.poll_bot(at);
            actor.publish(at);
            actor.share();
            actor.schedule(at);
            if actor
                .finished_at
                .is_some_and(|end| at.saturating_sub(end) >= 30000)
            {
                break;
            }
        }
        if let Some(owner) = actor.owner.upgrade() {
            owner.finish(actor.state.id(), true);
        }
        for sink in actor.sinks.iter().flatten() {
            sink.authority.close();
        }
    });
}
impl Actor {
    fn check_initial(&mut self, at: u64) {
        let Some(initial) = self.initial.as_ref() else {
            return;
        };
        if self.state.view(Seat::One).result.is_some() {
            self.initial = None;
            return;
        }
        let leases: Vec<_> = initial.admission.participants.iter().flatten().collect();
        let error = initial
            .admission
            .authorities
            .with_authorities(&leases, initial.admission.clock.now(), || ())
            .err();
        if at >= initial.deadline || error == Some(OnlineError::Unauthorized) {
            self.state.cancel_initial(at.min(initial.deadline));
            self.initial = None;
        } else if error.is_some() {
            self.state.abort(at);
            self.initial = None;
        }
    }
    fn attached_initial(&mut self, seat: Seat) {
        if let Some(initial) = self.initial.as_mut() {
            initial.admission.participants[seat.index()] = None;
            if initial.admission.participants.iter().all(Option::is_none) {
                self.initial = None;
            }
        }
    }
    fn poll_bot(&mut self, at: u64) {
        let Some(bot) = self.bot.as_mut() else {
            return;
        };
        self.state.advance(at);
        let seat = bot.seat;
        if self.state.bot_projection(seat).end.is_some() {
            self.bot = None;
            return;
        }
        match bot.poll(self.state.view(seat).revision, at) {
            Ok(Some(intent)) => {
                let analysis = matches!(
                    intent.action,
                    liar_core::game::Action::Open(_) | liar_core::game::Action::Accuse(_)
                );
                match self.state.apply_bot(seat, intent, at) {
                    Ok(true) if analysis => self.dirty[seat.index()] = true,
                    Ok(_) => {}
                    Err(_) => self.state.abort(at),
                }
            }
            Ok(None) => {}
            Err(_) => {
                self.state.abort(at);
                self.bot = None;
            }
        }
    }
    fn process(&mut self, ingress: Ingress) {
        let at = ingress.at;
        self.check_initial(at);
        match ingress.event {
            Event::Attach {
                authority,
                seat,
                outgoing,
                reply,
            } => {
                let pending = self.initial.as_ref().and_then(|initial| {
                    initial.admission.participants[seat.index()]
                        .clone()
                        .map(|lease| {
                            (
                                initial.admission.authorities.clone(),
                                lease,
                                initial.admission.clock.now(),
                            )
                        })
                });
                let mut attach = || {
                    self.authorities
                        .with_authority(&authority, self.auth_clock.now(), || {
                            self.state.attach(seat, at)
                        })
                };
                let result = if let Some((owners, lease, now)) = pending {
                    owners
                        .with_authority(&lease, now, attach)
                        .and_then(|result| result)
                } else {
                    attach()
                };
                match result {
                    Ok(Ok(epoch)) => {
                        self.sinks[seat.index()] = Some(Sink {
                            authority,
                            epoch,
                            outgoing,
                        });
                        self.delayed_disconnect[seat.index()] = None;
                        if reply.send(Ok(epoch)).is_err() {
                            self.retire(seat, at);
                        } else {
                            self.emit(
                                seat,
                                OnlinePayload::Snapshot {
                                    session_epoch: epoch,
                                    last_client_seq: self.state.last_client_seq(seat),
                                    view: self.state.view(seat),
                                },
                                at,
                            );
                            if self.sinks[seat.index()].is_some() {
                                self.attached_initial(seat);
                            }
                        }
                    }
                    Ok(Err(error)) | Err(error) => {
                        authority.close();
                        let _ = reply.send(Err(error));
                    }
                }
            }
            Event::Reject {
                authority,
                seat,
                code,
            } => {
                if self.sinks[seat.index()]
                    .as_ref()
                    .is_some_and(|s| s.authority.token() == authority.token())
                {
                    self.emit(seat, OnlinePayload::Error { code }, at);
                }
            }
            Event::Input {
                authority,
                seat,
                input,
            } => {
                if !self.sinks[seat.index()]
                    .as_ref()
                    .is_some_and(|s| s.authority.token() == authority.token())
                {
                    return;
                }
                let analysis = matches!(
                    input.action,
                    PublicAction::Open { .. } | PublicAction::Accuse { .. }
                );
                let ack =
                    self.authorities
                        .with_authority(&authority, self.auth_clock.now(), || {
                            self.state.apply(seat, input, at)
                        });
                match ack {
                    Ok(ack) => {
                        if analysis
                            && matches!(
                                ack,
                                OnlinePayload::Ack {
                                    status: AckStatus::Applied,
                                    duplicate: false,
                                    ..
                                }
                            )
                        {
                            self.dirty[seat.index()] = true;
                        }
                        self.emit(seat, ack, at);
                    }
                    Err(_) => self.retire(seat, at),
                }
            }
            Event::Disconnect {
                account,
                token,
                seat,
                epoch,
            } => {
                if self.sinks[seat.index()].as_ref().is_some_and(|s| {
                    s.authority.token() == token
                        && s.authority.account() == account
                        && s.epoch == epoch
                }) {
                    self.retire(seat, at);
                }
            }
            Event::Void { reply } => {
                let _ = reply.send(self.state.void(at));
            }
            Event::Tick => {
                if let Some(stored) = self.stored.as_mut() {
                    let completed = match stored.try_recv() {
                        Ok(result) => Some(result),
                        Err(oneshot::error::TryRecvError::Empty) => None,
                        Err(oneshot::error::TryRecvError::Closed) => {
                            Some(Err(OnlineError::Unavailable))
                        }
                    };
                    if let Some(result) = completed {
                        self.stored = None;
                        self.recorded(result, at);
                    }
                }
                for seat in [Seat::One, Seat::Two] {
                    let i = seat.index();
                    if self.sinks[i].as_ref().is_some_and(|s| {
                        self.authorities
                            .with_authority(&s.authority, self.auth_clock.now(), || ())
                            .is_err()
                    }) {
                        self.retire(seat, at);
                    }
                    if let Some((epoch, deadline)) = self.delayed_disconnect[i]
                        && at >= deadline
                    {
                        self.state.disconnect(seat, epoch, at);
                        self.delayed_disconnect[i] = None;
                    }
                    if self.work[i]
                        .as_ref()
                        .is_some_and(|work| at.saturating_sub(work.started) > 100)
                    {
                        self.work[i] = None;
                        self.dirty[i] = true;
                    }
                }
                self.state.advance(at);
            }
            Event::Proof {
                seat,
                token,
                result,
            } => {
                let i = seat.index();
                if self.work[i].as_ref().is_some_and(|work| {
                    work.token == token && at.saturating_sub(work.started) <= 100
                }) {
                    self.work[i] = None;
                    self.dirty[i] = match result {
                        Ok(result) => !self.state.commit_proof(result),
                        Err(_) => false,
                    };
                }
            }
        }
    }
    fn recorded(&mut self, result: Result<SaveResult, OnlineError>, at: u64) {
        self.recording = Some(if result.is_ok() {
            RecordingStatus::Saved
        } else {
            RecordingStatus::Failed
        });
        for seat in [Seat::One, Seat::Two] {
            self.emit(
                seat,
                OnlinePayload::MatchEnd {
                    view: self.state.view(seat),
                    recording: self.recording.expect("Set above"),
                },
                at,
            );
        }
        if let Some(owner) = self.owner.upgrade() {
            owner.recorded(self.state.id(), result.is_ok());
        }
    }
    fn retire(&mut self, seat: Seat, at: u64) {
        if let Some(sink) = self.sinks[seat.index()].take() {
            sink.authority.close();
            if self.authorities.is_replacement(&sink.authority) {
                self.delayed_disconnect[seat.index()] = Some((sink.epoch, at.saturating_add(2000)));
            } else {
                self.state.disconnect(seat, sink.epoch, at);
            }
        }
    }
    fn emit(&mut self, seat: Seat, payload: OnlinePayload, at: u64) {
        let i = seat.index();
        let Some(sink) = &self.sinks[i] else {
            return;
        };
        let Some(seq) = self.sequences[i].checked_add(1) else {
            self.retire(seat, at);
            return;
        };
        let event = OnlineEvent {
            v: PROTOCOL_VERSION,
            match_id: self.state.id().to_string(),
            server_seq: seq,
            server_time_ms: at,
            payload,
        };
        if matches!(
            self.authorities
                .with_authority(&sink.authority, self.auth_clock.now(), || sink
                    .outgoing
                    .try_send(event)
                    .is_ok()),
            Ok(true)
        ) {
            self.sequences[i] = seq;
        } else {
            self.retire(seat, at);
        }
    }
    fn publish(&mut self, at: u64) {
        let finished = if self.recording.is_none() {
            self.state.finished()
        } else {
            None
        };
        if let Some(result) = finished
            && self.recording.is_none()
        {
            self.finished_at = Some(at);
            self.recording = Some(RecordingStatus::Pending);
            if let Some(owner) = self.owner.upgrade() {
                owner.finish(self.state.id(), false);
            }
            let repository = self.results.clone();
            let (completed, stored) = oneshot::channel();
            self.stored = Some(stored);
            tokio::spawn(async move {
                let mut saved = Err(OnlineError::Unavailable);
                for retry in 0..3 {
                    saved = tokio::time::timeout(
                        Duration::from_secs(2),
                        repository.save(result.clone()),
                    )
                    .await
                    .unwrap_or(Err(OnlineError::Unavailable));
                    if saved.is_ok() {
                        break;
                    }
                    if retry < 2 {
                        tokio::time::sleep(Duration::from_millis(100)).await;
                    }
                }
                let _ = completed.send(saved);
            });
        }
        for (seat, view) in self.state.take_changes() {
            let payload = if let Some(recording) = self.recording {
                OnlinePayload::MatchEnd { view, recording }
            } else {
                OnlinePayload::Delta { view }
            };
            self.emit(seat, payload, at);
        }
    }
    /// After judging, storing and sending: a changed summary goes to the handle, nothing waits.
    fn share(&mut self) {
        let seats = self.state.live_seats();
        if seats == self.shared {
            return;
        }
        self.shared = seats;
        if let Some(handle) = self.handle.upgrade() {
            handle.share(seats);
        }
    }
    fn schedule(&mut self, at: u64) {
        if self.recording.is_some() {
            return;
        }
        for seat in [Seat::One, Seat::Two] {
            let i = seat.index();
            if !self.dirty[i] || self.work[i].is_some() {
                continue;
            }
            let Ok(permit) = self.proofs.clone().try_acquire_owned() else {
                continue;
            };
            let token = Uuid::new_v4();
            let job = self.state.proof_work(seat);
            self.work[i] = Some(Work { token, started: at });
            self.dirty[i] = false;
            let handle = self.handle.clone();
            tokio::spawn(async move {
                let result = tokio::task::spawn_blocking(move || {
                    let _permit = permit;
                    job.run()
                })
                .await
                .unwrap_or(Err(liar_core::game::Rejection::InvalidBoard));
                enqueue_weak(
                    &handle,
                    Event::Proof {
                        seat,
                        token,
                        result,
                    },
                );
            });
        }
        if let Some(bot) = self.bot.as_mut() {
            let seat = bot.seat;
            bot.schedule(
                self.state.bot_projection(seat),
                self.state.view(seat).revision,
                at,
            );
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use liar_core::{
        board::{Board, CellId},
        game::RuleEngine,
        rules::RulesSnapshot,
    };
    struct Clock;
    impl AuthClock for Clock {
        fn now(&self) -> i64 {
            18000
        }
    }
    struct Results;
    impl ResultRepository for Results {
        fn save(&self, _: FinishedMatch) -> PortFuture<'_, Result<SaveResult, OnlineError>> {
            Box::pin(async { Ok(SaveResult::Saved) })
        }
    }
    #[tokio::test]
    async fn storage_completion_does_not_depend_on_input_mailbox_admission() {
        let mut rules = RulesSnapshot::bundled().rules;
        rules.width = 3;
        rules.height = 3;
        rules.mines = 2;
        let rules = RulesSnapshot::from_rules(rules).unwrap();
        let board = Board::from_mines(rules.rules.board_spec(), &[CellId(5), CellId(7)]).unwrap();
        let mut state = MatchState::new(
            Uuid::new_v4(),
            RuleEngine::new(board, rules, 0).unwrap(),
            [Some(Uuid::new_v4()), None],
            [46; 8],
            0,
        )
        .unwrap();
        state.advance(243000);
        let shared = state.live_seats();
        let mut actor = Actor {
            state,
            shared,
            handle: Weak::new(),
            owner: Weak::new(),
            authorities: AuthorityRegistry::new(2).unwrap(),
            auth_clock: Arc::new(Clock),
            proofs: Arc::new(Semaphore::new(1)),
            results: Arc::new(Results),
            sinks: [None, None],
            delayed_disconnect: [None, None],
            sequences: [0; 2],
            work: [None, None],
            dirty: [false; 2],
            recording: None,
            finished_at: None,
            stored: None,
            bot: None,
            initial: None,
        };
        actor.publish(243000);
        assert_eq!(actor.recording, Some(RecordingStatus::Pending));
        tokio::task::yield_now().await;
        actor.process(Ingress {
            at: 243001,
            event: Event::Tick,
        });
        actor.publish(243001);
        assert_eq!(actor.recording, Some(RecordingStatus::Saved));
    }
}
