use liar_admin_protocol::{CommandSubmission, ConsoleCommand, public_types};
use liar_ops_protocol::{
    commands::{
        ActionReason, DismissReason, OpsCommand, ReportResolution, ReversalReason,
        SanctionDuration, VoidReason,
    },
    service::{NoticeKind, NoticeText, ServiceReason, SwitchKey},
};
use serde_json::{Value, json};
use uuid::Uuid;

fn pairs() -> Vec<(ConsoleCommand, OpsCommand)> {
    let account_id = Uuid::from_u128(1);
    let id = Uuid::from_u128(2);
    let mut pairs = vec![
        (
            ConsoleCommand::AccountResetNickname {
                account_id,
                reason: ActionReason::OffensiveNickname,
            },
            OpsCommand::AccountResetNickname {
                account_id,
                reason: ActionReason::OffensiveNickname,
            },
        ),
        (
            ConsoleCommand::SanctionLift {
                sanction_id: id,
                reason: ReversalReason::AppealAccepted,
            },
            OpsCommand::SanctionLift {
                sanction_id: id,
                reason: ReversalReason::AppealAccepted,
            },
        ),
        (
            ConsoleCommand::DailyInvalidate {
                completion_id: id,
                reason: ActionReason::CheatingSuspected,
            },
            OpsCommand::DailyInvalidate {
                completion_id: id,
                reason: ActionReason::CheatingSuspected,
            },
        ),
        (
            ConsoleCommand::DailyRestore {
                completion_id: id,
                reason: ReversalReason::IssuedInError,
            },
            OpsCommand::DailyRestore {
                completion_id: id,
                reason: ReversalReason::IssuedInError,
            },
        ),
    ];
    let texts = vec![NoticeText {
        locale: "en".into(),
        title: "Maintenance".into(),
        body: "Back soon.".into(),
    }];
    let reason = ServiceReason::PlannedMaintenance;
    pairs.extend([
        (
            ConsoleCommand::NoticePublish {
                notice_id: id,
                notice_kind: NoticeKind::Incident,
                starts_at: None,
                ends_at: 1_000,
                texts: texts.clone(),
                reason,
            },
            OpsCommand::NoticePublish {
                notice_id: id,
                notice_kind: NoticeKind::Incident,
                starts_at: None,
                ends_at: 1_000,
                texts: texts.clone(),
                reason,
            },
        ),
        (
            ConsoleCommand::NoticeWithdraw {
                notice_id: id,
                reason,
            },
            OpsCommand::NoticeWithdraw {
                notice_id: id,
                reason,
            },
        ),
        (
            ConsoleCommand::MaintenanceSchedule {
                window_id: id,
                starts_at: 600,
                ends_at: 1_200,
                texts: texts.clone(),
                reason,
            },
            OpsCommand::MaintenanceSchedule {
                window_id: id,
                starts_at: 600,
                ends_at: 1_200,
                texts,
                reason,
            },
        ),
        (
            ConsoleCommand::MaintenanceCancel {
                window_id: id,
                reason,
            },
            OpsCommand::MaintenanceCancel {
                window_id: id,
                reason,
            },
        ),
        (
            ConsoleCommand::MaintenanceEndNow {
                window_id: id,
                reason,
            },
            OpsCommand::MaintenanceEndNow {
                window_id: id,
                reason,
            },
        ),
        (
            ConsoleCommand::SwitchSet {
                key: SwitchKey::BotBackfill,
                enabled: false,
                revision: 4,
                reason: ServiceReason::IncidentResponse,
            },
            OpsCommand::SwitchSet {
                key: SwitchKey::BotBackfill,
                enabled: false,
                revision: 4,
                reason: ServiceReason::IncidentResponse,
            },
        ),
    ]);
    // The report, room and match commands of P5, sent from the queue and the live page.
    for resolution in [
        ReportResolution::Dismissed {
            reason: DismissReason::InsufficientEvidence,
        },
        ReportResolution::Actioned {
            reason: ActionReason::OffensiveNickname,
            sanction_id: Some(account_id),
        },
        ReportResolution::Actioned {
            reason: ActionReason::OffensiveRoomName,
            sanction_id: None,
        },
    ] {
        pairs.push((
            ConsoleCommand::ReportResolve {
                report_id: id,
                resolution,
            },
            OpsCommand::ReportResolve {
                report_id: id,
                resolution,
            },
        ));
    }
    let reason = ActionReason::OffensiveRoomName;
    pairs.extend([
        (
            ConsoleCommand::RoomClose {
                room_id: id,
                reason,
            },
            OpsCommand::RoomClose {
                room_id: id,
                reason,
            },
        ),
        (
            ConsoleCommand::RoomResetName {
                room_id: id,
                reason,
            },
            OpsCommand::RoomResetName {
                room_id: id,
                reason,
            },
        ),
        (
            ConsoleCommand::MatchVoid {
                match_id: id,
                reason: VoidReason::StuckMatch,
            },
            OpsCommand::MatchVoid {
                match_id: id,
                reason: VoidReason::StuckMatch,
            },
        ),
    ]);
    for duration in SanctionDuration::ALL {
        let reason = ActionReason::AbusivePlay;
        pairs.push((
            ConsoleCommand::AccountSuspend {
                account_id,
                duration,
                reason,
            },
            OpsCommand::AccountSuspend {
                account_id,
                duration,
                reason,
            },
        ));
        pairs.push((
            ConsoleCommand::AccountExcludeRanking {
                account_id,
                duration,
                reason,
            },
            OpsCommand::AccountExcludeRanking {
                account_id,
                duration,
                reason,
            },
        ));
    }
    pairs
}

#[test]
fn the_console_shape_is_the_ops_command_shape_for_every_command() {
    let pairs = pairs();
    assert_eq!(pairs.len(), 26);
    for (console, ops) in pairs {
        let wire = serde_json::to_value(&console).unwrap();
        assert_eq!(wire, serde_json::to_value(&ops).unwrap());
        assert_eq!(serde_json::from_value::<OpsCommand>(wire).unwrap(), ops);
        assert_eq!(OpsCommand::from(console), ops);
    }
}

#[test]
fn a_submission_is_read_strictly() {
    let key = Uuid::from_u128(9);
    let command = json!({"kind": "account_suspend", "account_id": Uuid::from_u128(1),
                         "duration": "7d", "reason": "abusive_play"});
    let body = json!({"command_key": key, "command": command, "memo": "seen in R-2291",
                      "confirmation": null});
    let submission: CommandSubmission = serde_json::from_value(body.clone()).unwrap();
    assert_eq!(submission.command_key, key);
    assert_eq!(submission.memo.as_deref(), Some("seen in R-2291"));
    assert!(matches!(
        submission.command,
        OpsCommand::AccountSuspend {
            duration: SanctionDuration::Days7,
            ..
        }
    ));
    let mut extra = body.clone();
    extra["force"] = Value::Bool(true);
    assert!(serde_json::from_value::<CommandSubmission>(extra).is_err());
    let mut inner = body;
    inner["command"]["note"] = json!("free text never reaches the game server");
    assert!(serde_json::from_value::<CommandSubmission>(inner).is_err());
}

#[test]
fn the_console_types_are_exported() {
    let source = public_types();
    for name in [
        "ConsoleCommand",
        "CommandSubmission",
        "CommandOutcome",
        "CommandResult",
        "SanctionDuration",
        "ActionReason",
        "ReversalReason",
        "SanctionView",
        "NoticeText",
        "NoticeKind",
        "ServiceReason",
        "SwitchKey",
        "ServiceNoticeKind",
        "NoticeState",
        "NoticeView",
        "WindowState",
        "WindowView",
        "SwitchView",
        "ServiceView",
    ] {
        assert!(source.contains(&format!("export type {name} ")), "{name}");
    }
    assert!(source.contains("command: ConsoleCommand"));
}
