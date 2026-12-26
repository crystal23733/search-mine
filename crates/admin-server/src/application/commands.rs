use super::Gate;
use crate::{
    domain::{
        AdminError, AuditDetail, AuditRecord, Audited, Prerequisite, RECONCILE_DAYS,
        RECONCILE_SETTLING, Retype, command_permission, entry_permission, memo, prerequisite,
    },
    ports::{At, AuditStore, CommandSender, CurrentSession, Delivery, ReadModel, Store},
};
use liar_admin_protocol::{
    AuditOutcome, AuditReconciliation, CommandOutcome, CommandSubmission, RecoveryState,
};
use liar_ops_protocol::commands::{CommandFamily, CommandReceipt, CommandRequest, OpsActor};
use std::{collections::HashSet, sync::Arc};
use uuid::Uuid;

/// A command younger than this may still be on its way, so its silence means nothing yet.
pub const SETTLE_AFTER: i64 = 60;
/// The game server keeps receipts this long; past it, an unanswered command cannot be settled.
pub const RECEIPT_KEPT: i64 = 7 * 86_400;
pub const SETTLE_BATCH: i64 = 100;

/// Sanction, daily record, notice, maintenance and switch commands: checked here, applied by
/// the game server.
pub struct CommandService {
    store: Arc<dyn Store>,
    reads: Arc<dyn ReadModel>,
    sender: Arc<dyn CommandSender>,
}
impl CommandService {
    pub fn new(
        store: Arc<dyn Store>,
        reads: Arc<dyn ReadModel>,
        sender: Arc<dyn CommandSender>,
    ) -> Self {
        Self {
            store,
            reads,
            sender,
        }
    }

    /// `session` has already passed the gate for the command's `entry_permission`.
    pub async fn run(
        &self,
        gate: &Gate,
        session: &CurrentSession,
        submission: CommandSubmission,
        at: At,
    ) -> Result<CommandOutcome, AdminError> {
        let CommandSubmission {
            command_key,
            command,
            memo: note,
            confirmation,
        } = submission;
        if command_key.is_nil() {
            return Err(AdminError::Invalid);
        }
        // The same check the game server makes; what is sent is the stored form of the texts.
        let command = command.checked().ok_or(AdminError::Invalid)?;
        let audited = Audited::of(&command);
        let note = memo(note.as_deref())?;
        // Player data stays closed during a recovery, and so do changes to it. Notices,
        // maintenance and switches are about the service and may be needed during one.
        if command.family() == CommandFamily::Sanctions
            && self.reads.recovery().await? != RecoveryState::Active
        {
            return Err(AdminError::Quarantined);
        }
        let (target, lifting_permanent) = match prerequisite(&command) {
            Prerequisite::Nothing => (None, false),
            Prerequisite::Account(id) => (
                Some(Retype::Account(
                    self.reads.account(id).await?.ok_or(AdminError::NotFound)?,
                )),
                false,
            ),
            Prerequisite::Sanction(id) => {
                let sanction = self.reads.sanction(id).await?.ok_or(AdminError::NotFound)?;
                (None, sanction.permanent())
            }
            Prerequisite::MatchTail(id) => (Some(Retype::MatchTail(id)), false),
        };
        let permission = command_permission(&command, lifting_permanent);
        if permission != entry_permission(&command) {
            gate.require(session, permission, at).await?;
        }
        match (target, confirmation) {
            (Some(retype), typed) => {
                if !retype.confirms(typed.as_deref().unwrap_or_default()) {
                    let record = AuditRecord::denied(
                        at.request_id,
                        Some(session.operator_id),
                        audited.action,
                        "confirmation_mismatch",
                    )
                    // Unkeyed: nothing was sent, and a keyed row would read as this key's result.
                    .on(audited.target);
                    self.store.append(record, at.now).await?;
                    return Err(AdminError::ConfirmationMismatch);
                }
            }
            (None, Some(_)) => return Err(AdminError::Invalid),
            (None, None) => {}
        }
        let asked = AuditRecord::requested(
            at.request_id,
            session.operator_id,
            command_key,
            &audited,
            note,
        );
        // Without this row, the command is not sent.
        self.store.append(asked.clone(), at.now).await?;
        let request = CommandRequest {
            command_key,
            actor: OpsActor {
                operator_id: session.operator_id,
                role: session.role,
            },
            command,
        };
        // An unknown result leaves the request unsettled; a retry with the same key or the next
        // start settles it.
        let delivery = self.sender.send(request).await?;
        let (record, answer) = settle(&asked, delivery);
        self.store.append(record, at.now).await?;
        answer
    }
}

fn settled(asked: &AuditRecord, receipt: &CommandReceipt) -> AuditRecord {
    asked.settle(
        AuditOutcome::Succeeded,
        None,
        AuditDetail::Receipt {
            result: receipt.result,
            result_ref: receipt.result_ref,
        },
    )
}

fn settle(
    asked: &AuditRecord,
    delivery: Delivery,
) -> (AuditRecord, Result<CommandOutcome, AdminError>) {
    match delivery {
        Delivery::Done(receipt) => (
            settled(asked, &receipt),
            Ok(CommandOutcome {
                result: receipt.result,
                result_ref: receipt.result_ref,
            }),
        ),
        Delivery::Forbidden => (
            asked.settle(
                AuditOutcome::Denied,
                Some("role_required"),
                AuditDetail::None,
            ),
            Err(AdminError::Forbidden),
        ),
        Delivery::KeyReused => (
            asked.settle(
                AuditOutcome::Failed,
                Some("command_key_reused"),
                AuditDetail::None,
            ),
            Err(AdminError::Conflict),
        ),
        Delivery::Refused => (
            asked.settle(
                AuditOutcome::Failed,
                Some("commands_unavailable"),
                AuditDetail::None,
            ),
            Err(AdminError::Unavailable),
        ),
    }
}

impl CommandService {
    /// KR2's weekly check. The receipts come from the game's view and the audits from the
    /// console's own rows, two connections, so the keys are matched here.
    pub async fn reconciliation(&self, now: i64) -> Result<AuditReconciliation, AdminError> {
        let window = self
            .reads
            .command_receipts(RECONCILE_DAYS, RECONCILE_SETTLING)
            .await?;
        let audited: HashSet<Uuid> = if window.receipts.is_empty() {
            HashSet::new()
        } else {
            self.store
                .succeeded(window.keys())
                .await?
                .into_iter()
                .collect()
        };
        Ok(window.reconcile(&audited, now))
    }
}

/// Run at start: asks the game server what became of commands whose result was never written.
/// Returns how many were settled; the rest wait for the next start.
pub async fn settle_unconfirmed(
    store: &dyn AuditStore,
    sender: &dyn CommandSender,
    now: i64,
) -> Result<usize, AdminError> {
    let pending = store
        .unsettled(now - RECEIPT_KEPT, now - SETTLE_AFTER, SETTLE_BATCH)
        .await?;
    let mut count = 0;
    for asked in pending {
        let Some(key) = asked.command_key else {
            continue;
        };
        let record = match sender.receipt(key).await {
            Ok(Some(receipt)) if receipt.command_key == key => settled(&asked, &receipt),
            Ok(None) => asked.settle(
                AuditOutcome::Failed,
                Some("not_received"),
                AuditDetail::None,
            ),
            Ok(Some(_)) | Err(_) => continue,
        };
        store.append(record, now).await?;
        count += 1;
    }
    Ok(count)
}
