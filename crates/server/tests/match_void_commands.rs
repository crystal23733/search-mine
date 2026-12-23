use liar_ops_protocol::{
    Role,
    commands::{CommandReceipt, CommandRequest, CommandResult, OpsActor, OpsCommand, VoidReason},
};
use liar_server::operations::{
    Accepted, CommandAccess, CommandFuture, CommandRefusal, CommandService, CommandStore,
    MatchOperations, MatchesUnavailable, MemoryEffect, PlayWithdrawal, StoreRefusal, Stored,
    VoidTarget, void_result,
};
use std::sync::{Arc, Mutex};
use uuid::Uuid;

const KEY: Uuid = Uuid::from_u128(0x0d6f_1c2e_3b4a_4c5d_8e6f_7a8b_9c0d_1e2f);
const OPERATOR: Uuid = Uuid::from_u128(0x1111_2222_3333_4444_8555_6666_7777_8888);
const MATCH: Uuid = Uuid::from_u128(0x5555_6666_7777_4888_8999_aaaa_bbbb_cccc);

#[test]
fn a_void_applies_once_to_a_running_match_and_never_rewrites_an_ended_one() {
    use CommandResult::*;
    for (target, expected) in [
        (VoidTarget::Voided, Applied),
        (VoidTarget::Ended { by_operator: true }, Unchanged),
        (VoidTarget::Ended { by_operator: false }, Conflict),
        (VoidTarget::Missing, NotFound),
    ] {
        assert_eq!(void_result(target), expected, "{target:?}");
    }
}

/// Runs the effect only for a key without a receipt, as the database store does.
#[derive(Default)]
struct Store {
    saved: Mutex<Option<CommandReceipt>>,
    applied: Mutex<usize>,
}
impl CommandStore for Store {
    fn apply(&self, _: Accepted) -> CommandFuture<'_, Result<Stored, StoreRefusal>> {
        *self.applied.lock().unwrap() += 1;
        Box::pin(async { Err(StoreRefusal::Unavailable) })
    }
    fn apply_in_memory(
        &self,
        accepted: Accepted,
        effect: MemoryEffect,
    ) -> CommandFuture<'_, Result<Stored, StoreRefusal>> {
        let saved = self.saved.lock().unwrap().clone();
        Box::pin(async move {
            if let Some(receipt) = saved {
                return Ok(Stored {
                    receipt,
                    fresh: false,
                });
            }
            let result = effect().await?;
            Ok(Stored {
                receipt: CommandReceipt {
                    command_key: accepted.request.command_key,
                    kind: accepted.request.command.kind().into(),
                    result,
                    result_ref: accepted.request.command.target(),
                    accepted_at: 1_800_000_000,
                },
                fresh: true,
            })
        })
    }
    fn receipt(&self, _: Uuid) -> CommandFuture<'_, Result<Option<CommandReceipt>, StoreRefusal>> {
        Box::pin(async { Ok(None) })
    }
}

#[derive(Default)]
struct Matches {
    calls: Mutex<Vec<Uuid>>,
    answer: Mutex<Option<Result<VoidTarget, MatchesUnavailable>>>,
}
impl MatchOperations for Matches {
    fn void(&self, id: Uuid) -> CommandFuture<'_, Result<VoidTarget, MatchesUnavailable>> {
        self.calls.lock().unwrap().push(id);
        let answer = self
            .answer
            .lock()
            .unwrap()
            .unwrap_or(Ok(VoidTarget::Voided));
        Box::pin(async move { answer })
    }
}

#[derive(Default)]
struct Withdrawal(Mutex<usize>);
impl PlayWithdrawal for Withdrawal {
    fn withdraw(&self, _: Uuid) {
        *self.0.lock().unwrap() += 1;
    }
}

fn request(role: Role) -> CommandRequest {
    CommandRequest {
        command_key: KEY,
        actor: OpsActor {
            operator_id: OPERATOR,
            role,
        },
        command: OpsCommand::MatchVoid {
            match_id: MATCH,
            reason: VoidReason::CheatingSuspected,
        },
    }
}

#[tokio::test]
async fn an_owner_voids_a_match_held_in_memory_and_a_retry_does_not_act_again() {
    let store = Arc::new(Store::default());
    let matches = Arc::new(Matches::default());
    let withdrawal = Arc::new(Withdrawal::default());
    let service =
        CommandService::new(store.clone(), withdrawal.clone()).with_matches(matches.clone());
    let receipt = service.run(request(Role::Owner)).await.unwrap();
    assert_eq!(
        (receipt.kind.as_str(), receipt.result, receipt.result_ref),
        ("match_void", CommandResult::Applied, Some(MATCH))
    );
    assert_eq!(*matches.calls.lock().unwrap(), [MATCH]);
    assert_eq!(*store.applied.lock().unwrap(), 0);
    assert_eq!(*withdrawal.0.lock().unwrap(), 0);
    for (answer, expected) in [
        (
            VoidTarget::Ended { by_operator: true },
            CommandResult::Unchanged,
        ),
        (
            VoidTarget::Ended { by_operator: false },
            CommandResult::Conflict,
        ),
        (VoidTarget::Missing, CommandResult::NotFound),
    ] {
        *matches.answer.lock().unwrap() = Some(Ok(answer));
        assert_eq!(
            service.run(request(Role::Owner)).await.unwrap().result,
            expected
        );
    }
    *store.saved.lock().unwrap() = Some(receipt.clone());
    let calls = matches.calls.lock().unwrap().len();
    assert_eq!(service.run(request(Role::Owner)).await, Ok(receipt));
    assert_eq!(matches.calls.lock().unwrap().len(), calls);
}

#[tokio::test]
async fn a_void_is_refused_without_the_owner_the_matches_or_the_setting() {
    let matches = Arc::new(Matches::default());
    let service = || {
        CommandService::new(Arc::new(Store::default()), Arc::new(Withdrawal::default()))
            .with_matches(matches.clone())
    };
    assert_eq!(
        service().run(request(Role::Moderator)).await,
        Err(CommandRefusal::Forbidden)
    );
    assert_eq!(
        service()
            .with_access(CommandAccess::Operations)
            .run(request(Role::Owner))
            .await,
        Err(CommandRefusal::Disabled)
    );
    assert!(matches.calls.lock().unwrap().is_empty());
    let without = CommandService::new(Arc::new(Store::default()), Arc::new(Withdrawal::default()));
    assert_eq!(
        without.run(request(Role::Owner)).await,
        Err(CommandRefusal::Unavailable)
    );
    *matches.answer.lock().unwrap() = Some(Err(MatchesUnavailable));
    assert_eq!(
        service().run(request(Role::Owner)).await,
        Err(CommandRefusal::Unavailable)
    );
}
