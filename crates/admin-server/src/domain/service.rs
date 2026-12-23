//! Notices, maintenance windows and switches as the console lists them.
use liar_admin_protocol::{
    LiveStatus, NoticeState, NoticeText, NoticeView, ServiceNoticeKind, ServiceReason, ServiceView,
    SwitchKey, SwitchView, WindowState, WindowView,
};
use serde::Deserialize;
use std::collections::HashMap;
use uuid::Uuid;

/// A notice as the read view holds it; operators are named later from the operator list.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct NoticeRow {
    pub id: Uuid,
    pub kind: ServiceNoticeKind,
    pub state: NoticeState,
    pub starts_at: i64,
    pub ends_at: i64,
    pub withdrawn_at: Option<i64>,
    pub reason: ServiceReason,
    pub created_by: Option<Uuid>,
    pub withdrawn_by: Option<Uuid>,
    pub texts: Vec<NoticeText>,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct WindowRow {
    pub id: Uuid,
    pub state: WindowState,
    pub starts_at: i64,
    pub ends_at: i64,
    pub ended_early: bool,
    pub reason: ServiceReason,
    pub close_reason: Option<ServiceReason>,
    pub created_by: Option<Uuid>,
    pub closed_by: Option<Uuid>,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct SwitchRow {
    pub key: SwitchKey,
    pub enabled: bool,
    pub revision: i64,
    pub reason: Option<ServiceReason>,
    pub updated_at: Option<i64>,
    pub updated_by: Option<Uuid>,
}

/// Rows in the order the views give them: newest start first.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ServiceRows {
    pub notices: Vec<NoticeRow>,
    pub windows: Vec<WindowRow>,
    pub switches: Vec<SwitchRow>,
}
impl ServiceRows {
    /// Switches come in the order the game names them; an unknown operator becomes null.
    pub fn view(self, now: i64, live: LiveStatus, names: &HashMap<Uuid, String>) -> ServiceView {
        let name = |id: Option<Uuid>| id.and_then(|id| names.get(&id).cloned());
        let mut switches = self.switches;
        switches.sort_by_key(|row| SwitchKey::ALL.iter().position(|key| *key == row.key));
        ServiceView {
            now,
            live,
            notices: self
                .notices
                .into_iter()
                .map(|row| NoticeView {
                    id: row.id,
                    kind: row.kind,
                    state: row.state,
                    starts_at: row.starts_at,
                    ends_at: row.ends_at,
                    withdrawn_at: row.withdrawn_at,
                    reason: row.reason,
                    created_by: name(row.created_by),
                    withdrawn_by: name(row.withdrawn_by),
                    texts: row.texts,
                })
                .collect(),
            windows: self
                .windows
                .into_iter()
                .map(|row| WindowView {
                    id: row.id,
                    state: row.state,
                    starts_at: row.starts_at,
                    ends_at: row.ends_at,
                    ended_early: row.ended_early,
                    reason: row.reason,
                    close_reason: row.close_reason,
                    created_by: name(row.created_by),
                    closed_by: name(row.closed_by),
                })
                .collect(),
            switches: switches
                .into_iter()
                .map(|row| SwitchView {
                    key: row.key,
                    enabled: row.enabled,
                    revision: row.revision,
                    reason: row.reason,
                    updated_at: row.updated_at,
                    updated_by: name(row.updated_by),
                })
                .collect(),
        }
    }
}
