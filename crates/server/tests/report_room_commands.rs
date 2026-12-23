use liar_ops_protocol::{
    Role,
    commands::{
        ActionReason, CommandReceipt, CommandRequest, CommandResult, DismissReason, OpsActor,
        OpsCommand, ReportResolution,
    },
};
use liar_server::operations::{
    Accepted, CommandAccess, CommandFuture, CommandRefusal, CommandService, CommandStore,
    MemoryEffect, PlayWithdrawal, ReportStatus, RoomOperations, RoomsUnavailable, StoreRefusal,
    Stored, resolve_result,
};
use std::sync::{Arc, Mutex};
use uuid::Uuid;

const KEY: Uuid = Uuid::from_u128(0x0d6f_1c2e_3b4a_4c5d_8e6f_7a8b_9c0d_1e2f);
const OPERATOR: Uuid = Uuid::from_u128(0x1111_2222_3333_4444_8555_6666_7777_8888);
const ROOM: Uuid = Uuid::from_u128(0x3333_4444_5555_4666_8777_8888_9999_aaaa);
const SANCTION: Uuid = Uuid::from_u128(0x4444_5555_6666_4777_8888_9999_aaaa_bbbb);

fn dismissed() -> ReportResolution {
    ReportResolution::Dismissed {
        reason: DismissReason::NoViolation,
    }
}
fn actioned(sanction_id: Option<Uuid>) -> ReportResolution {
    ReportResolution::Actioned {
        reason: ActionReason::AbusivePlay,
        sanction_id,
    }
}

#[test]
fn an_open_report_is_resolved_once_and_a_different_answer_later_conflicts() {
    use CommandResult::*;
    use ReportStatus::*;
    let other = Uuid::from_u128(9);
    for (target, resolution, fits, expected) in [
        (None, dismissed(), true, NotFound),
        (Some((Open, None)), dismissed(), true, Applied),
        (Some((Open, None)), actioned(None), true, Applied),
        (Some((Open, None)), actioned(Some(SANCTION)), true, Applied),
        // The measure must exist and be the reported account's.
        (
            Some((Open, None)),
            actioned(Some(SANCTION)),
            false,
            Conflict,
        ),
        (Some((Dismissed, None)), dismissed(), true, Unchanged),
        (Some((Dismissed, None)), actioned(None), true, Conflict),
        (Some((Actioned, None)), actioned(None), true, Unchanged),
        (
            Some((Actioned, Some(SANCTION))),
            actioned(Some(SANCTION)),
            true,
            Unchanged,
        ),
        (
            Some((Actioned, Some(other))),
            actioned(Some(SANCTION)),
            true,
            Conflict,
        ),
        (
            Some((Actioned, Some(SANCTION))),
            actioned(None),
            true,
            Conflict,
        ),
        (Some((Actioned, None)), dismissed(), true, Conflict),
    ] {
        assert_eq!(
            resolve_result(target, &resolution, fits),
            expected,
            "{target:?} {resolution:?} {fits}"
        );
    }
}

/// Answers a memory command as the database would: a saved receipt is returned as it is,
/// otherwise the effect runs and its result is kept.
#[derive(Default)]
struct Store {
    saved: Mutex<Option<CommandReceipt>>,
    applied: Mutex<Vec<Accepted>>,
    remembered: Mutex<Vec<Accepted>>,
}
impl CommandStore for Store {
    fn apply(&self, accepted: Accepted) -> CommandFuture<'_, Result<Stored, StoreRefusal>> {
        let receipt = receipt(
            accepted.request.command.kind(),
            CommandResult::Applied,
            true,
        );
        self.applied.lock().unwrap().push(accepted);
        Box::pin(async move { receipt })
    }
    fn apply_in_memory(
        &self,
        accepted: Accepted,
        effect: MemoryEffect,
    ) -> CommandFuture<'_, Result<Stored, StoreRefusal>> {
        let kind = accepted.request.command.kind();
        self.remembered.lock().unwrap().push(accepted);
        let saved = self.saved.lock().unwrap().clone();
        Box::pin(async move {
            match saved {
                Some(saved) => Ok(Stored {
                    receipt: saved,
                    fresh: false,
                }),
                None => receipt(kind, effect().await?, true),
            }
        })
    }
    fn receipt(&self, _: Uuid) -> CommandFuture<'_, Result<Option<CommandReceipt>, StoreRefusal>> {
        Box::pin(async { Ok(None) })
    }
}

fn receipt(kind: &str, result: CommandResult, fresh: bool) -> Result<Stored, StoreRefusal> {
    Ok(Stored {
        receipt: CommandReceipt {
            command_key: KEY,
            kind: kind.into(),
            result,
            result_ref: Some(ROOM),
            accepted_at: 1_800_000_000,
        },
        fresh,
    })
}

#[derive(Default)]
struct Rooms {
    calls: Mutex<Vec<(&'static str, Uuid)>>,
    answer: Mutex<Option<Result<CommandResult, RoomsUnavailable>>>,
}
impl Rooms {
    fn answer(&self) -> Result<CommandResult, RoomsUnavailable> {
        self.answer
            .lock()
            .unwrap()
            .unwrap_or(Ok(CommandResult::Applied))
    }
}
impl RoomOperations for Rooms {
    fn close(&self, room: Uuid) -> Result<CommandResult, RoomsUnavailable> {
        self.calls.lock().unwrap().push(("close", room));
        self.answer()
    }
    fn reset_name(&self, room: Uuid) -> Result<CommandResult, RoomsUnavailable> {
        self.calls.lock().unwrap().push(("reset_name", room));
        self.answer()
    }
}

#[derive(Default)]
struct Withdrawal(Mutex<Vec<Uuid>>);
impl PlayWithdrawal for Withdrawal {
    fn withdraw(&self, account: Uuid) {
        self.0.lock().unwrap().push(account);
    }
}

fn request(command: OpsCommand) -> CommandRequest {
    CommandRequest {
        command_key: KEY,
        actor: OpsActor {
            operator_id: OPERATOR,
            role: Role::Moderator,
        },
        command,
    }
}
fn close() -> OpsCommand {
    OpsCommand::RoomClose {
        room_id: ROOM,
        reason: ActionReason::OffensiveRoomName,
    }
}
fn rename() -> OpsCommand {
    OpsCommand::RoomResetName {
        room_id: ROOM,
        reason: ActionReason::OffensiveRoomName,
    }
}

#[tokio::test]
async fn room_commands_act_on_memory_only_when_their_key_has_no_receipt() {
    for (command, call) in [(close(), "close"), (rename(), "reset_name")] {
        for answer in [
            CommandResult::Applied,
            CommandResult::Unchanged,
            CommandResult::NotFound,
        ] {
            let store = Arc::new(Store::default());
            let rooms = Arc::new(Rooms::default());
            *rooms.answer.lock().unwrap() = Some(Ok(answer));
            let withdrawal = Arc::new(Withdrawal::default());
            let service =
                CommandService::new(store.clone(), withdrawal.clone()).with_rooms(rooms.clone());
            let receipt = service.run(request(command.clone())).await.unwrap();
            assert_eq!(receipt.result, answer);
            assert_eq!(*rooms.calls.lock().unwrap(), vec![(call, ROOM)]);
            assert!(store.applied.lock().unwrap().is_empty());
            assert_eq!(
                store.remembered.lock().unwrap()[0].request,
                request(command.clone())
            );
            // A room command never takes anyone out of waiting play by account.
            assert!(withdrawal.0.lock().unwrap().is_empty());
        }
        // A retried key answers with its receipt and leaves the rooms alone.
        let store = Arc::new(Store::default());
        let saved = receipt(command.kind(), CommandResult::Applied, false)
            .unwrap()
            .receipt;
        *store.saved.lock().unwrap() = Some(saved.clone());
        let rooms = Arc::new(Rooms::default());
        let service =
            CommandService::new(store, Arc::new(Withdrawal::default())).with_rooms(rooms.clone());
        assert_eq!(service.run(request(command.clone())).await, Ok(saved));
        assert!(rooms.calls.lock().unwrap().is_empty());
        // A lobby that cannot act now is unavailable, and nothing is recorded for the key.
        let rooms = Arc::new(Rooms::default());
        *rooms.answer.lock().unwrap() = Some(Err(RoomsUnavailable));
        let service =
            CommandService::new(Arc::new(Store::default()), Arc::new(Withdrawal::default()))
                .with_rooms(rooms);
        assert_eq!(
            service.run(request(command.clone())).await,
            Err(CommandRefusal::Unavailable)
        );
    }
}

#[tokio::test]
async fn without_rooms_or_with_only_operations_open_nothing_is_touched() {
    let store = Arc::new(Store::default());
    let service = CommandService::new(store.clone(), Arc::new(Withdrawal::default()));
    for command in [close(), rename()] {
        assert_eq!(
            service.run(request(command)).await,
            Err(CommandRefusal::Unavailable)
        );
    }
    assert!(store.remembered.lock().unwrap().is_empty());
    let rooms = Arc::new(Rooms::default());
    let operations = CommandService::new(store.clone(), Arc::new(Withdrawal::default()))
        .with_rooms(rooms.clone())
        .with_access(CommandAccess::Operations);
    for command in [
        close(),
        rename(),
        OpsCommand::ReportResolve {
            report_id: ROOM,
            resolution: dismissed(),
        },
    ] {
        assert_eq!(
            operations.run(request(command)).await,
            Err(CommandRefusal::Disabled)
        );
    }
    assert!(rooms.calls.lock().unwrap().is_empty());
    assert!(store.applied.lock().unwrap().is_empty());
}

#[tokio::test]
async fn a_report_is_resolved_in_the_database_with_its_measure_checked_first() {
    let store = Arc::new(Store::default());
    let rooms = Arc::new(Rooms::default());
    let service = CommandService::new(store.clone(), Arc::new(Withdrawal::default()))
        .with_rooms(rooms.clone());
    let resolve = request(OpsCommand::ReportResolve {
        report_id: ROOM,
        resolution: actioned(Some(SANCTION)),
    });
    assert_eq!(
        service.run(resolve.clone()).await.unwrap().result,
        CommandResult::Applied
    );
    assert_eq!(store.applied.lock().unwrap()[0].request, resolve);
    assert!(store.remembered.lock().unwrap().is_empty());
    assert!(rooms.calls.lock().unwrap().is_empty());
    // A viewer cannot resolve a report or touch a room.
    for command in [close(), resolve.command.clone()] {
        let mut viewer = request(command);
        viewer.actor.role = Role::Viewer;
        assert_eq!(service.run(viewer).await, Err(CommandRefusal::Forbidden));
    }
}
