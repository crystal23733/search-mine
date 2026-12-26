//! The report queue: which reports a page holds, and how it continues.
use super::AdminError;
use liar_admin_protocol::{
    ActionReason, ReportContextKind, ReportReasonCount, ReportResolution, ReportStatus,
    ReportSummary, ReportView,
};
use serde::Deserialize;
use std::collections::HashMap;
use uuid::Uuid;

pub const REPORT_PAGE: usize = 20;

/// Which reports a page lists. Open ones wait oldest first; the others read newest first.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReportFilter {
    #[default]
    Open,
    Actioned,
    Dismissed,
    All,
}
impl ReportFilter {
    pub const fn status(self) -> Option<ReportStatus> {
        match self {
            Self::Open => Some(ReportStatus::Open),
            Self::Actioned => Some(ReportStatus::Actioned),
            Self::Dismissed => Some(ReportStatus::Dismissed),
            Self::All => None,
        }
    }
    pub const fn oldest_first(self) -> bool {
        matches!(self, Self::Open)
    }
}

/// The last row of a page: the second it arrived and its ID.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReportCursor {
    pub created_at: i64,
    pub id: Uuid,
}
impl ReportCursor {
    pub fn encode(&self) -> String {
        format!("{}:{}", self.created_at, self.id.hyphenated())
    }
    pub fn parse(value: &str) -> Result<Self, AdminError> {
        let (seconds, id) = value.split_once(':').ok_or(AdminError::Invalid)?;
        // Digits only: no sign, space or other spelling of the same number.
        if seconds.is_empty() || seconds.len() > 12 || !seconds.bytes().all(|b| b.is_ascii_digit())
        {
            return Err(AdminError::Invalid);
        }
        Ok(Self {
            created_at: seconds.parse().map_err(|_| AdminError::Invalid)?,
            id: Uuid::try_parse(id).map_err(|_| AdminError::Invalid)?,
        })
    }
}

/// A report as the read view holds it; the operator is named later from the operator list.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct ReportRow {
    pub id: Uuid,
    pub reason: ActionReason,
    pub context_kind: ReportContextKind,
    pub context_id: Uuid,
    pub target_id: Uuid,
    pub target_nickname: Option<String>,
    pub reported_text: Option<String>,
    pub created_at: i64,
    pub status: ReportStatus,
    pub resolved_at: Option<i64>,
    pub resolution: Option<ReportResolution>,
    pub resolved_by: Option<Uuid>,
    pub target_reports: i32,
}
impl ReportRow {
    pub fn cursor(&self) -> ReportCursor {
        ReportCursor {
            created_at: self.created_at,
            id: self.id,
        }
    }
    pub fn view(self, names: &HashMap<Uuid, String>) -> ReportView {
        ReportView {
            id: self.id,
            reason: self.reason,
            context_kind: self.context_kind,
            context_id: self.context_id,
            target_id: self.target_id,
            target_nickname: self.target_nickname,
            reported_text: self.reported_text,
            created_at: self.created_at,
            status: self.status,
            resolved_at: self.resolved_at,
            resolution: self.resolution,
            resolved_by: self.resolved_by.and_then(|id| names.get(&id).cloned()),
            target_reports: self.target_reports,
        }
    }
}

/// Totals over the whole queue as the read view counts them.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct ReportCounts {
    pub open: i32,
    pub received_day: i32,
    pub overdue: i32,
    /// Open reports by reason; a reason with none is absent.
    pub open_by_reason: Vec<ReportReasonCount>,
    pub resolved_month: i32,
    pub resolution_p90: Option<i64>,
}
impl ReportCounts {
    /// Every reason in its fixed order, so the filters keep their places.
    pub fn summary(self) -> ReportSummary {
        let by_reason = ActionReason::ALL
            .into_iter()
            .map(|reason| ReportReasonCount {
                reason,
                open: self
                    .open_by_reason
                    .iter()
                    .find(|count| count.reason == reason)
                    .map_or(0, |count| count.open),
            })
            .collect();
        ReportSummary {
            open: self.open,
            received_day: self.received_day,
            overdue: self.overdue,
            by_reason,
            resolved_month: self.resolved_month,
            resolution_p90: self.resolution_p90,
        }
    }
}
