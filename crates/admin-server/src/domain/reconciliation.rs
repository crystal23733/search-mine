//! KR2: each command the game server applied has a succeeded audit of the same key.
use liar_admin_protocol::{AuditReconciliation, MissingAudit};
use serde::Deserialize;
use std::collections::HashSet;
use uuid::Uuid;

/// The game server keeps receipts this long; the comparison covers all of it.
pub const RECONCILE_DAYS: i64 = 7;
/// Younger receipts may have their result audit still being written.
pub const RECONCILE_SETTLING: i64 = 60;
pub const MISSING_SHOWN: usize = 50;

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct ReceiptRow {
    pub command_key: Uuid,
    pub command_kind: String,
    pub accepted_at: i64,
}

/// Receipts accepted in `(from, until]` by the database clock, oldest first.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct ReceiptWindow {
    pub from: i64,
    pub until: i64,
    pub receipts: Vec<ReceiptRow>,
}
impl ReceiptWindow {
    pub fn keys(&self) -> Vec<Uuid> {
        self.receipts.iter().map(|row| row.command_key).collect()
    }

    /// A key is one command however often it was sent; its receipt is matched once.
    pub fn reconcile(self, audited: &HashSet<Uuid>, now: i64) -> AuditReconciliation {
        let receipts = self.receipts.len() as i32;
        let (matched, missing): (Vec<_>, Vec<_>) = self
            .receipts
            .into_iter()
            .partition(|row| audited.contains(&row.command_key));
        AuditReconciliation {
            now,
            from: self.from,
            until: self.until,
            receipts,
            audited: matched.len() as i32,
            missing: missing
                .into_iter()
                .take(MISSING_SHOWN)
                .map(|row| MissingAudit {
                    command_key: row.command_key,
                    command_kind: row.command_kind,
                    accepted_at: row.accepted_at,
                })
                .collect(),
        }
    }
}
