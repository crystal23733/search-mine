//! HTTP contract between the operator web app and the operator API. TypeScript is generated
//! from these types; the public game client never imports them.
pub mod commands;
mod reads;
pub use commands::*;
pub use liar_ops_protocol::{Permission, Role};
pub use reads::*;
use serde::{Deserialize, Serialize};
use ts_rs::{Config, TS};
use uuid::Uuid;

/// Sent with every state-changing request. A cross-site form cannot add it.
pub const REQUEST_HEADER: &str = "x-liar-admin";
/// Marks automatic refreshes, which must not keep an unattended session alive.
pub const BACKGROUND_HEADER: &str = "x-liar-admin-background";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum Environment {
    Production,
    Staging,
    Development,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum OperatorStatus {
    Active,
    Disabled,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct OperatorView {
    pub id: Uuid,
    pub display_name: String,
    pub role: Role,
    pub status: OperatorStatus,
    #[ts(type = "number")]
    pub created_at: i64,
    #[ts(type = "number | null")]
    pub disabled_at: Option<i64>,
    #[ts(type = "number")]
    pub revision: i64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct SessionView {
    pub environment: Environment,
    pub operator_id: Uuid,
    pub session_id: Uuid,
    pub display_name: String,
    pub role: Role,
    pub permissions: Vec<Permission>,
    #[ts(type = "number")]
    pub now: i64,
    #[ts(type = "number")]
    pub idle_expires_at: i64,
    #[ts(type = "number")]
    pub absolute_expires_at: i64,
    #[ts(type = "number | null")]
    pub reauth_until: Option<i64>,
}

/// Readable before signing in: only what the sign-in screen has to show.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct EntryView {
    pub environment: Environment,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct RedeemInvitation {
    pub code: String,
}

/// `options` is the WebAuthn JSON for `navigator.credentials`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct PasskeyOptions {
    #[ts(type = "unknown")]
    pub options: serde_json::Value,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct PasskeyAssertion {
    #[ts(type = "unknown")]
    pub credential: serde_json::Value,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct EnrollOperator {
    pub display_name: String,
    pub passkey_label: String,
    #[ts(type = "unknown")]
    pub credential: serde_json::Value,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct AddPasskey {
    pub label: String,
    #[ts(type = "unknown")]
    pub credential: serde_json::Value,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct PasskeyView {
    pub id: Uuid,
    pub label: String,
    #[ts(type = "number")]
    pub created_at: i64,
    #[ts(type = "number | null")]
    pub last_used_at: Option<i64>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct OwnSessionView {
    pub id: Uuid,
    pub current: bool,
    #[ts(type = "number")]
    pub created_at: i64,
    #[ts(type = "number")]
    pub last_seen_at: i64,
    #[ts(type = "number")]
    pub absolute_expires_at: i64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct CreateInvitation {
    pub role: Role,
    /// The disabled operator this invitation brings back; none invites someone new.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub returning_operator_id: Option<Uuid>,
}

/// The code is shown once; only its hash is stored.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct InvitationView {
    pub code: String,
    pub role: Role,
    #[ts(type = "number")]
    pub expires_at: i64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct ChangeRole {
    pub role: Role,
    #[ts(type = "number")]
    pub revision: i64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct DisableOperator {
    #[ts(type = "number")]
    pub revision: i64,
}

macro_rules! actions {
    ($($variant:ident = $name:literal),* $(,)?) => {
        /// Every action the operator service records. The web app labels each of them.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
        pub enum AuditAction { $(#[serde(rename = $name)] $variant),* }
        impl AuditAction {
            pub const ALL: &[Self] = &[$(Self::$variant),*];
            pub const fn as_str(self) -> &'static str {
                match self { $(Self::$variant => $name),* }
            }
        }
    };
}
actions! {
    LoginSucceeded = "login.succeeded",
    LoginDenied = "login.denied",
    LoggedOut = "login.ended",
    ReauthSucceeded = "reauth.succeeded",
    ReauthDenied = "reauth.denied",
    RequestDenied = "request.denied",
    OperatorEnrolled = "operator.enrolled",
    OperatorInvited = "operator.invited",
    OperatorRoleChanged = "operator.role_changed",
    OperatorDisabled = "operator.disabled",
    OperatorReactivated = "operator.reactivated",
    PasskeyAdded = "passkey.added",
    PasskeyRemoved = "passkey.removed",
    SessionRevoked = "session.revoked",
    AccountViewed = "account.viewed",
    MatchViewed = "match.viewed",
    NicknameReset = "sanction.nickname_reset",
    AccountSuspended = "sanction.suspend",
    RankingExcluded = "sanction.exclude_ranking",
    SanctionLifted = "sanction.lift",
    DailyInvalidated = "daily.invalidate",
    DailyRestored = "daily.restore",
    NoticePublished = "notice.publish",
    NoticeWithdrawn = "notice.withdraw",
    MaintenanceScheduled = "maintenance.schedule",
    MaintenanceCancelled = "maintenance.cancel",
    MaintenanceEnded = "maintenance.end_now",
    SwitchChanged = "switch.set",
    ReportResolved = "report.resolve",
    RoomClosed = "room.close",
    RoomNameReset = "room.reset_name",
    MatchVoided = "match.void",
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum AuditOutcome {
    Requested,
    Succeeded,
    Failed,
    Denied,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct AuditEventView {
    pub id: Uuid,
    #[ts(type = "number")]
    pub occurred_at: i64,
    pub operator_id: Option<Uuid>,
    pub operator_name: Option<String>,
    pub action: String,
    pub target_kind: Option<String>,
    pub target_ref: Option<String>,
    pub outcome: AuditOutcome,
    pub reason_code: Option<String>,
    #[ts(type = "Record<string, string>")]
    pub detail: serde_json::Map<String, serde_json::Value>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct AuditPage {
    pub events: Vec<AuditEventView>,
    pub next_before: Option<Uuid>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum AdminErrorCode {
    Invalid,
    Unauthenticated,
    Forbidden,
    ReauthRequired,
    NotFound,
    Conflict,
    LastOwner,
    LimitReached,
    InvitationInvalid,
    PasskeyRejected,
    RateLimited,
    /// The retyped name or account ID does not match the target.
    ConfirmationMismatch,
    /// Player data is closed while a restored database is being checked.
    Quarantined,
    /// The game server's private listener did not answer.
    LiveUnavailable,
    Unavailable,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct AdminErrorView {
    pub error: AdminErrorCode,
}

pub fn public_types() -> String {
    let config = Config::default();
    let mut source = String::from("// Generated from Rust; do not edit.\n");
    macro_rules! export {
        ($($name:ty),* $(,)?) => {$(
            source.push_str("export ");
            // ts-rs leaves a space before each field comment.
            for line in <$name>::decl(&config).lines() {
                source.push_str(line.trim_end());
                source.push('\n');
            }
        )*};
    }
    export!(
        Role,
        Permission,
        Environment,
        OperatorStatus,
        OperatorView,
        SessionView,
        EntryView,
        RedeemInvitation,
        PasskeyOptions,
        PasskeyAssertion,
        EnrollOperator,
        AddPasskey,
        PasskeyView,
        OwnSessionView,
        CreateInvitation,
        InvitationView,
        ChangeRole,
        DisableOperator,
        AuditAction,
        AuditOutcome,
        AuditEventView,
        AuditPage,
        RecoveryState,
        MatchMode,
        MatchEnd,
        MatchOutcome,
        AccountSummary,
        SearchResults,
        ReportStatus,
        ReportContextKind,
        ReportView,
        ReportReasonCount,
        ReportSummary,
        ReportQueue,
        AccountMatch,
        AccountDetail,
        PlayerKind,
        MatchPlayer,
        MatchDetail,
        DailyDay,
        DailyRecord,
        RecentActivity,
        WeeklyMetric,
        ReturnMetric,
        Admission,
        LiveSnapshot,
        LiveState,
        LiveStatus,
        MissingAudit,
        AuditReconciliation,
        WindowSpan,
        ServiceSummary,
        DashboardView,
        LiveRoomPhase,
        LiveRoom,
        LiveRooms,
        LiveMatchKind,
        SeatConnection,
        LiveParticipant,
        LiveMatchView,
        LiveMatchesView,
        JobName,
        RunOutcome,
        JobRunView,
        JobStatus,
        JobsView,
        AdminErrorCode,
        AdminErrorView,
        SanctionKind,
        SanctionState,
        SanctionView,
        SanctionDuration,
        ActionReason,
        ReversalReason,
        DismissReason,
        VoidReason,
        ReportResolution,
        CommandResult,
        NoticeKind,
        NoticeText,
        ServiceReason,
        SwitchKey,
        ConsoleCommand,
        CommandSubmission,
        CommandOutcome,
        ServiceNoticeKind,
        NoticeState,
        NoticeView,
        WindowState,
        WindowView,
        SwitchView,
        ServiceView,
    );
    let actions: Vec<_> = AuditAction::ALL.iter().map(|a| a.as_str()).collect();
    source.push_str(&format!(
        "export const AUDIT_ACTIONS: readonly AuditAction[] = {actions:?};\n"
    ));
    source.push_str(&format!(
        "export const REQUEST_HEADER = {REQUEST_HEADER:?};\nexport const BACKGROUND_HEADER = {BACKGROUND_HEADER:?};\n"
    ));
    source
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typescript_covers_every_type_without_opaque_numbers() {
        let source = public_types();
        for name in [
            "Role",
            "Permission",
            "SessionView",
            "AuditPage",
            "DashboardView",
            "SearchResults",
            "AccountDetail",
            "MatchDetail",
            "DailyRecord",
            "JobsView",
            "LiveRooms",
            "LiveMatchesView",
            "AdminErrorCode",
        ] {
            assert!(source.contains(&format!("export type {name} ")), "{name}");
        }
        assert!(!source.contains("bigint"));
        // Field comments must not leave trailing spaces in the checked-in file.
        assert!(source.lines().all(|line| line == line.trim_end()));
        for action in AuditAction::ALL {
            // The name in the database, in JSON and in TypeScript is the same one.
            assert_eq!(serde_json::to_value(action).unwrap(), action.as_str());
        }
        assert!(source.contains("export const REQUEST_HEADER = \"x-liar-admin\";"));
    }

    #[test]
    fn requests_reject_unknown_fields() {
        assert!(
            serde_json::from_str::<ChangeRole>(r#"{"role":"owner","revision":1,"force":true}"#)
                .is_err()
        );
    }
}
