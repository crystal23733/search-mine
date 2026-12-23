use axum::{
    body::{Body, to_bytes},
    http::{Request, StatusCode},
};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use liar_ops_protocol::{
    Role,
    commands::{
        ActionReason, COMMANDS_PATH, CommandReceipt, CommandRequest, CommandResult, OpsActor,
        OpsCommand, ReversalReason, SanctionDuration, receipt_path,
    },
    live::{LiveMatches, LiveRooms, LiveSnapshot},
    service::{NoticeKind, NoticeText, ServiceReason, SwitchKey},
    signing::{OpsKeys, Request as Signed},
};
use liar_protocol::online::OnlineError;
use liar_server::{
    auth::AuthClock,
    operations::{
        Accepted, CommandAccess, CommandFuture, CommandRefusal, CommandService, CommandStore,
        DailyState, Forbidden, LiveSource, MemoryEffect, NoticeState, OpsConfigError,
        PlayWithdrawal, SanctionKind, SanctionState, ServiceRefresh, StoreRefusal, Stored,
        WindowState, command_digest, invalidate_result, lift_result, load_ops_config,
        maintenance_close_result, notice_withdraw_result, ops_router, ops_router_with_commands,
        publish_result, reset_result, restore_result, sanction_result, schedule_result,
        switch_result,
    },
};
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};
use tower::ServiceExt;
use uuid::Uuid;

const NOW: i64 = 1_800_000_000;
const KEY: Uuid = Uuid::from_u128(0x0d6f_1c2e_3b4a_4c5d_8e6f_7a8b_9c0d_1e2f);
const OPERATOR: Uuid = Uuid::from_u128(0x1111_2222_3333_4444_8555_6666_7777_8888);
const ACCOUNT: Uuid = Uuid::from_u128(0x2222_3333_4444_4555_8666_7777_8888_9999);

#[test]
fn each_command_is_decided_from_its_target_alone() {
    let sanction = |kind, permanent, ended| {
        Some(SanctionState {
            kind,
            permanent,
            ended,
        })
    };
    use CommandResult::*;
    use SanctionKind::*;
    assert_eq!(lift_result(None, Role::Moderator), Ok(NotFound));
    assert_eq!(
        lift_result(sanction(PlaySuspension, false, false), Role::Moderator),
        Ok(Applied)
    );
    assert_eq!(
        lift_result(sanction(RankingExclusion, false, true), Role::Moderator),
        Ok(Unchanged)
    );
    // A reset already happened and leaves nothing to lift.
    assert_eq!(
        lift_result(sanction(NicknameReset, false, true), Role::Owner),
        Ok(Unchanged)
    );
    // Only an owner undoes what only an owner may issue, even when it is already over.
    for ended in [false, true] {
        assert_eq!(
            lift_result(sanction(PlaySuspension, true, ended), Role::Moderator),
            Err(Forbidden)
        );
        assert_eq!(
            lift_result(sanction(PlaySuspension, true, ended), Role::Viewer),
            Err(Forbidden)
        );
    }
    assert_eq!(
        lift_result(sanction(RankingExclusion, true, false), Role::Owner),
        Ok(Applied)
    );
    assert_eq!(
        lift_result(sanction(PlaySuspension, false, false), Role::Viewer),
        Err(Forbidden)
    );
    assert_eq!(invalidate_result(None), NotFound);
    assert_eq!(invalidate_result(Some(DailyState::Counted)), Applied);
    assert_eq!(invalidate_result(Some(DailyState::Invalidated)), Unchanged);
    assert_eq!(restore_result(None), NotFound);
    assert_eq!(restore_result(Some(DailyState::Invalidated)), Applied);
    assert_eq!(restore_result(Some(DailyState::Counted)), Unchanged);
    assert_eq!(reset_result(None), NotFound);
    assert_eq!(reset_result(Some(true)), Applied);
    assert_eq!(reset_result(Some(false)), Unchanged);
    assert_eq!(sanction_result(false), NotFound);
    assert_eq!(sanction_result(true), Applied);
    assert_eq!(
        [NicknameReset, PlaySuspension, RankingExclusion].map(SanctionKind::as_str),
        ["nickname_reset", "play_suspension", "ranking_exclusion"]
    );
    assert_eq!(SanctionKind::parse("ban"), None);
    assert_eq!(SanctionKind::parse("play_suspension"), Some(PlaySuspension));
}

fn request(role: Role, command: OpsCommand) -> CommandRequest {
    CommandRequest {
        command_key: KEY,
        actor: OpsActor {
            operator_id: OPERATOR,
            role,
        },
        command,
    }
}

fn suspend(duration: SanctionDuration) -> OpsCommand {
    OpsCommand::AccountSuspend {
        account_id: ACCOUNT,
        duration,
        reason: ActionReason::AbusivePlay,
    }
}

#[test]
fn the_digest_names_the_operator_and_the_command_but_not_the_key_or_role() {
    let first = command_digest(&request(Role::Moderator, suspend(SanctionDuration::Days7)));
    let mut again = request(Role::Owner, suspend(SanctionDuration::Days7));
    again.command_key = Uuid::from_u128(9);
    assert_eq!(command_digest(&again), first);
    let mut other = request(Role::Moderator, suspend(SanctionDuration::Days7));
    other.actor.operator_id = Uuid::from_u128(5);
    assert_ne!(command_digest(&other), first);
    assert_ne!(
        command_digest(&request(Role::Moderator, suspend(SanctionDuration::Days3))),
        first
    );
}

/// Keeps what reached it and answers with what the test prepared.
#[derive(Default)]
struct Store {
    applied: Mutex<Vec<Accepted>>,
    answer: Mutex<Option<Result<Stored, StoreRefusal>>>,
    receipts: Mutex<HashMap<Uuid, CommandReceipt>>,
    broken: bool,
}
impl Store {
    fn answering(answer: Result<Stored, StoreRefusal>) -> Arc<Self> {
        Arc::new(Self {
            answer: Mutex::new(Some(answer)),
            ..Self::default()
        })
    }
}
impl CommandStore for Store {
    fn apply(&self, accepted: Accepted) -> CommandFuture<'_, Result<Stored, StoreRefusal>> {
        self.applied.lock().unwrap().push(accepted);
        let answer = self
            .answer
            .lock()
            .unwrap()
            .take()
            .unwrap_or(Err(StoreRefusal::Unavailable));
        Box::pin(async move { answer })
    }
    fn apply_in_memory(
        &self,
        accepted: Accepted,
        _: MemoryEffect,
    ) -> CommandFuture<'_, Result<Stored, StoreRefusal>> {
        self.apply(accepted)
    }
    fn receipt(
        &self,
        key: Uuid,
    ) -> CommandFuture<'_, Result<Option<CommandReceipt>, StoreRefusal>> {
        let found = if self.broken {
            Err(StoreRefusal::Unavailable)
        } else {
            Ok(self.receipts.lock().unwrap().get(&key).cloned())
        };
        Box::pin(async move { found })
    }
}

#[derive(Default)]
struct Withdrawal(Mutex<Vec<Uuid>>);
impl PlayWithdrawal for Withdrawal {
    fn withdraw(&self, account: Uuid) {
        self.0.lock().unwrap().push(account);
    }
}

fn receipt(kind: &str, result: CommandResult) -> CommandReceipt {
    CommandReceipt {
        command_key: KEY,
        kind: kind.into(),
        result,
        result_ref: Some(Uuid::from_u128(77)),
        accepted_at: NOW,
    }
}

fn stored(kind: &str, result: CommandResult, fresh: bool) -> Result<Stored, StoreRefusal> {
    Ok(Stored {
        receipt: receipt(kind, result),
        fresh,
    })
}

#[tokio::test]
async fn roles_and_ids_are_checked_before_anything_is_stored() {
    let store = Arc::new(Store::default());
    let withdrawal = Arc::new(Withdrawal::default());
    let service = CommandService::new(store.clone(), withdrawal.clone());
    for (role, command) in [
        (Role::Moderator, suspend(SanctionDuration::Permanent)),
        (
            Role::Moderator,
            OpsCommand::AccountExcludeRanking {
                account_id: ACCOUNT,
                duration: SanctionDuration::Permanent,
                reason: ActionReason::CheatingSuspected,
            },
        ),
        (Role::Viewer, suspend(SanctionDuration::Days1)),
        (
            Role::Viewer,
            OpsCommand::DailyRestore {
                completion_id: ACCOUNT,
                reason: ReversalReason::IssuedInError,
            },
        ),
    ] {
        assert_eq!(
            service.run(request(role, command)).await,
            Err(CommandRefusal::Forbidden)
        );
    }
    let nil_key = CommandRequest {
        command_key: Uuid::nil(),
        ..request(Role::Owner, suspend(SanctionDuration::Days1))
    };
    let mut nil_operator = request(Role::Owner, suspend(SanctionDuration::Days1));
    nil_operator.actor.operator_id = Uuid::nil();
    for bad in [
        nil_key,
        nil_operator,
        request(
            Role::Owner,
            OpsCommand::AccountSuspend {
                account_id: Uuid::nil(),
                duration: SanctionDuration::Days1,
                reason: ActionReason::AbusivePlay,
            },
        ),
        request(
            Role::Owner,
            OpsCommand::AccountResetNickname {
                account_id: Uuid::nil(),
                reason: ActionReason::OffensiveNickname,
            },
        ),
        request(
            Role::Owner,
            OpsCommand::AccountExcludeRanking {
                account_id: Uuid::nil(),
                duration: SanctionDuration::Days1,
                reason: ActionReason::AbusivePlay,
            },
        ),
        request(
            Role::Owner,
            OpsCommand::SanctionLift {
                sanction_id: Uuid::nil(),
                reason: ReversalReason::EarlyRelease,
            },
        ),
        request(
            Role::Owner,
            OpsCommand::DailyInvalidate {
                completion_id: Uuid::nil(),
                reason: ActionReason::CheatingSuspected,
            },
        ),
        request(
            Role::Owner,
            OpsCommand::DailyRestore {
                completion_id: Uuid::nil(),
                reason: ReversalReason::IssuedInError,
            },
        ),
    ] {
        assert_eq!(service.run(bad).await, Err(CommandRefusal::Malformed));
    }
    assert!(store.applied.lock().unwrap().is_empty());
    assert!(withdrawal.0.lock().unwrap().is_empty());
}

#[tokio::test]
async fn the_store_answer_is_passed_on_with_the_digest_it_was_given() {
    for (answer, expected) in [
        (Err(StoreRefusal::Forbidden), CommandRefusal::Forbidden),
        (Err(StoreRefusal::KeyReused), CommandRefusal::KeyReused),
        (Err(StoreRefusal::Unavailable), CommandRefusal::Unavailable),
    ] {
        let store = Store::answering(answer);
        let service = CommandService::new(store.clone(), Arc::new(Withdrawal::default()));
        let lift = request(
            Role::Moderator,
            OpsCommand::SanctionLift {
                sanction_id: ACCOUNT,
                reason: ReversalReason::AppealAccepted,
            },
        );
        assert_eq!(service.run(lift.clone()).await, Err(expected));
        let applied = store.applied.lock().unwrap();
        assert_eq!(applied.len(), 1);
        assert_eq!(applied[0].request, lift);
        assert_eq!(applied[0].digest, command_digest(&lift));
    }
}

#[tokio::test]
async fn only_a_first_suspension_or_reset_takes_the_account_out_of_waiting_play() {
    let reset = OpsCommand::AccountResetNickname {
        account_id: ACCOUNT,
        reason: ActionReason::OffensiveNickname,
    };
    let exclude = OpsCommand::AccountExcludeRanking {
        account_id: ACCOUNT,
        duration: SanctionDuration::Days7,
        reason: ActionReason::AbusivePlay,
    };
    for (role, command, answer, withdrawn) in [
        (
            Role::Moderator,
            suspend(SanctionDuration::Days7),
            stored("account_suspend", CommandResult::Applied, true),
            true,
        ),
        (
            Role::Owner,
            suspend(SanctionDuration::Permanent),
            stored("account_suspend", CommandResult::Applied, true),
            true,
        ),
        (
            Role::Moderator,
            reset.clone(),
            stored("account_reset_nickname", CommandResult::Applied, true),
            true,
        ),
        // Retried keys, unchanged targets and other measures leave waiting play alone.
        (
            Role::Moderator,
            suspend(SanctionDuration::Days7),
            stored("account_suspend", CommandResult::Applied, false),
            false,
        ),
        (
            Role::Moderator,
            reset,
            stored("account_reset_nickname", CommandResult::Unchanged, true),
            false,
        ),
        (
            Role::Moderator,
            suspend(SanctionDuration::Days7),
            stored("account_suspend", CommandResult::NotFound, true),
            false,
        ),
        (
            Role::Moderator,
            exclude,
            stored("account_exclude_ranking", CommandResult::Applied, true),
            false,
        ),
    ] {
        let withdrawal = Arc::new(Withdrawal::default());
        let service = CommandService::new(Store::answering(answer.clone()), withdrawal.clone());
        assert_eq!(
            service.run(request(role, command.clone())).await,
            Ok(answer.unwrap().receipt)
        );
        let expected: Vec<Uuid> = if withdrawn { vec![ACCOUNT] } else { vec![] };
        assert_eq!(
            *withdrawal.0.lock().unwrap(),
            expected,
            "{}",
            command.kind()
        );
    }
}

struct Clock;
impl AuthClock for Clock {
    fn now(&self) -> i64 {
        NOW
    }
}

struct Idle;
impl LiveSource for Idle {
    fn snapshot(&self) -> Result<LiveSnapshot, OnlineError> {
        Err(OnlineError::Unavailable)
    }
    fn rooms(&self, _: Option<Uuid>) -> Result<LiveRooms, OnlineError> {
        Err(OnlineError::Unavailable)
    }
    fn matches(&self, _: Option<Uuid>) -> Result<LiveMatches, OnlineError> {
        Err(OnlineError::Unavailable)
    }
}

fn key_file(byte: u8) -> String {
    format!(
        r#"{{"current":1,"keys":[{{"version":1,"key":"{}"}}]}}"#,
        URL_SAFE_NO_PAD.encode([byte; 32])
    )
}

fn keys() -> Arc<OpsKeys> {
    Arc::new(OpsKeys::parse(&key_file(7)).unwrap())
}

fn signed(by: &OpsKeys, method: &str, target: &str, body: &[u8]) -> Request<Body> {
    let signature = by
        .sign(
            Signed {
                method,
                target,
                body,
            },
            NOW,
            &Uuid::new_v4().to_string(),
        )
        .unwrap();
    let mut request = Request::builder().method(method).uri(target);
    for (name, value) in signature.headers() {
        request = request.header(name, value);
    }
    request.body(Body::from(body.to_vec())).unwrap()
}

async fn send(router: &axum::Router, request: Request<Body>) -> (StatusCode, Value) {
    let response = router.clone().oneshot(request).await.unwrap();
    let status = response.status();
    assert_eq!(response.headers().get("cache-control").unwrap(), "no-store");
    let body = to_bytes(response.into_body(), 1 << 20).await.unwrap();
    (status, serde_json::from_slice(&body).unwrap())
}

fn post(body: &[u8]) -> Request<Body> {
    signed(&keys(), "POST", COMMANDS_PATH, body)
}

fn body(role: Role, command: OpsCommand) -> Vec<u8> {
    serde_json::to_vec(&request(role, command)).unwrap()
}

#[tokio::test]
async fn the_command_routes_exist_only_when_commands_are_enabled() {
    let closed = ops_router(Arc::new(Idle), keys(), Arc::new(Clock));
    let suspend = body(Role::Moderator, suspend(SanctionDuration::Days7));
    for request in [
        post(&suspend),
        signed(&keys(), "GET", &receipt_path(KEY), b""),
    ] {
        assert_eq!(
            send(&closed, request).await,
            (StatusCode::NOT_FOUND, json!({"code": "not_found"}))
        );
    }
}

fn open(store: Arc<Store>) -> axum::Router {
    let service = CommandService::new(store, Arc::new(Withdrawal::default()));
    ops_router_with_commands(Arc::new(Idle), Arc::new(service), keys(), Arc::new(Clock))
}

#[tokio::test]
async fn commands_answer_with_their_receipt_or_a_code() {
    let suspend = body(Role::Moderator, suspend(SanctionDuration::Days7));
    let router = open(Store::answering(stored(
        "account_suspend",
        CommandResult::Applied,
        true,
    )));
    assert_eq!(
        send(&router, post(&suspend)).await,
        (
            StatusCode::OK,
            json!({"command_key": KEY, "kind": "account_suspend", "result": "applied",
                   "result_ref": Uuid::from_u128(77), "accepted_at": NOW})
        )
    );
    for (answer, status, code) in [
        (
            Err(StoreRefusal::Forbidden),
            StatusCode::FORBIDDEN,
            "forbidden",
        ),
        (
            Err(StoreRefusal::KeyReused),
            StatusCode::CONFLICT,
            "command_key_reused",
        ),
        (
            Err(StoreRefusal::Unavailable),
            StatusCode::SERVICE_UNAVAILABLE,
            "unavailable",
        ),
    ] {
        let router = open(Store::answering(answer));
        assert_eq!(
            send(&router, post(&suspend)).await,
            (status, json!({"code": code}))
        );
    }
    let store = Arc::new(Store::default());
    let router = open(store.clone());
    let mut memo: Value = serde_json::from_slice(&suspend).unwrap();
    memo["command"]["memo"] = json!("said something");
    for bad in [
        b"not json".to_vec(),
        b"{}".to_vec(),
        serde_json::to_vec(&memo).unwrap(),
        body(
            Role::Moderator,
            OpsCommand::DailyInvalidate {
                completion_id: Uuid::nil(),
                reason: ActionReason::CheatingSuspected,
            },
        ),
    ] {
        assert_eq!(
            send(&router, post(&bad)).await,
            (StatusCode::BAD_REQUEST, json!({"code": "malformed"}))
        );
    }
    assert_eq!(
        send(
            &router,
            post(&body(
                Role::Moderator,
                self::suspend(SanctionDuration::Permanent)
            ))
        )
        .await,
        (StatusCode::FORBIDDEN, json!({"code": "forbidden"}))
    );
    // The signature still comes first, and it covers the body.
    let other = OpsKeys::parse(&key_file(8)).unwrap();
    let mut tampered = post(&suspend);
    *tampered.body_mut() = Body::from(body(
        Role::Owner,
        self::suspend(SanctionDuration::Permanent),
    ));
    for request in [signed(&other, "POST", COMMANDS_PATH, &suspend), tampered] {
        assert_eq!(
            send(&router, request).await,
            (StatusCode::UNAUTHORIZED, json!({"code": "unauthorized"}))
        );
    }
    assert!(store.applied.lock().unwrap().is_empty());
}

#[tokio::test]
async fn a_receipt_can_be_read_back_by_its_key() {
    let store = Arc::new(Store::default());
    store
        .receipts
        .lock()
        .unwrap()
        .insert(KEY, receipt("daily_restore", CommandResult::Unchanged));
    let router = open(store);
    assert_eq!(
        send(&router, signed(&keys(), "GET", &receipt_path(KEY), b"")).await,
        (
            StatusCode::OK,
            json!({"command_key": KEY, "kind": "daily_restore", "result": "unchanged",
                   "result_ref": Uuid::from_u128(77), "accepted_at": NOW})
        )
    );
    assert_eq!(
        send(
            &router,
            signed(&keys(), "GET", &receipt_path(Uuid::from_u128(4)), b"")
        )
        .await,
        (StatusCode::NOT_FOUND, json!({"code": "not_found"}))
    );
    let upper = format!("{COMMANDS_PATH}/{}", KEY.to_string().to_uppercase());
    let nil = format!("{COMMANDS_PATH}/{}", Uuid::nil());
    for target in [upper.as_str(), nil.as_str(), "/ops/v1/commands/abc"] {
        assert_eq!(
            send(&router, signed(&keys(), "GET", target, b"")).await,
            (StatusCode::BAD_REQUEST, json!({"code": "malformed"}))
        );
    }
    let broken = open(Arc::new(Store {
        broken: true,
        ..Store::default()
    }));
    assert_eq!(
        send(&broken, signed(&keys(), "GET", &receipt_path(KEY), b"")).await,
        (
            StatusCode::SERVICE_UNAVAILABLE,
            json!({"code": "unavailable"})
        )
    );
}

fn settings(values: &[(&str, &str)]) -> impl Fn(&str) -> Option<String> + use<> {
    let values: HashMap<String, String> = values
        .iter()
        .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
        .collect();
    move |name| values.get(name).cloned()
}

#[test]
fn commands_open_only_when_asked_for_by_name() {
    let keys = key_file(7);
    let base = [
        ("LIAR_OPS_BIND", "ops-listener:3100"),
        ("LIAR_OPS_KEYS", keys.as_str()),
    ];
    let with = |value| {
        let mut values = base.to_vec();
        values.push(("LIAR_OPS_COMMANDS", value));
        load_ops_config(settings(&values))
    };
    let access = |value| with(value).unwrap().unwrap().commands;
    assert_eq!(
        load_ops_config(settings(&base)).unwrap().unwrap().commands,
        CommandAccess::Disabled
    );
    assert_eq!(access("disabled"), CommandAccess::Disabled);
    assert_eq!(access("operations"), CommandAccess::Operations);
    assert_eq!(access("enabled"), CommandAccess::All);
    for value in ["true", "ENABLED", "", "sanctions"] {
        assert_eq!(with(value).unwrap_err(), OpsConfigError);
    }
    // Commands need the listener they arrive on.
    for value in ["enabled", "operations"] {
        assert_eq!(
            load_ops_config(settings(&[("LIAR_OPS_COMMANDS", value)])).unwrap_err(),
            OpsConfigError
        );
    }
    assert!(
        load_ops_config(settings(&[("LIAR_OPS_COMMANDS", "disabled")]))
            .unwrap()
            .is_none()
    );
}

fn notice(texts: Vec<NoticeText>) -> OpsCommand {
    OpsCommand::NoticePublish {
        notice_id: ACCOUNT,
        notice_kind: NoticeKind::Info,
        starts_at: None,
        ends_at: NOW,
        texts,
        reason: ServiceReason::ServiceAnnouncement,
    }
}

fn notice_text(locale: &str, title: &str, body: &str) -> NoticeText {
    NoticeText {
        locale: locale.into(),
        title: title.into(),
        body: body.into(),
    }
}

#[test]
fn notices_windows_and_switches_are_decided_from_what_was_read() {
    assert_eq!(publish_result(true, 2, false), CommandResult::Applied);
    for (timely, active, taken) in [(false, 0, false), (true, 3, false), (true, 0, true)] {
        assert_eq!(
            publish_result(timely, active, taken),
            CommandResult::Conflict
        );
    }
    assert_eq!(
        schedule_result(true, false, 2, false),
        CommandResult::Applied
    );
    for (timely, overlaps, active, taken) in [
        (false, false, 0, false),
        (true, true, 0, false),
        (true, false, 3, false),
        (true, false, 0, true),
    ] {
        assert_eq!(
            schedule_result(timely, overlaps, active, taken),
            CommandResult::Conflict
        );
    }
    assert_eq!(notice_withdraw_result(None), CommandResult::NotFound);
    assert_eq!(
        notice_withdraw_result(Some(NoticeState::Showing)),
        CommandResult::Applied
    );
    assert_eq!(
        notice_withdraw_result(Some(NoticeState::Closed)),
        CommandResult::Unchanged
    );
    for (state, cancel, end_now) in [
        (None, CommandResult::NotFound, CommandResult::NotFound),
        (
            Some(WindowState::Scheduled),
            CommandResult::Applied,
            CommandResult::Conflict,
        ),
        (
            Some(WindowState::Paused),
            CommandResult::Conflict,
            CommandResult::Applied,
        ),
        (
            Some(WindowState::Closed),
            CommandResult::Unchanged,
            CommandResult::Unchanged,
        ),
    ] {
        assert_eq!(maintenance_close_result(state, false), cancel, "{state:?}");
        assert_eq!(maintenance_close_result(state, true), end_now, "{state:?}");
    }
    assert_eq!(switch_result(None, false, 0), CommandResult::NotFound);
    assert_eq!(
        switch_result(Some((true, 4)), false, 4),
        CommandResult::Applied
    );
    assert_eq!(
        switch_result(Some((false, 4)), false, 4),
        CommandResult::Unchanged
    );
    assert_eq!(
        switch_result(Some((true, 5)), false, 4),
        CommandResult::Conflict
    );
    assert_eq!(
        switch_result(Some((true, 5)), true, 4),
        CommandResult::Conflict
    );
}

#[tokio::test]
async fn service_commands_are_checked_normalized_and_never_take_anyone_out_of_play() {
    let store = Store::answering(stored("notice_publish", CommandResult::Applied, true));
    let withdrawal = Arc::new(Withdrawal::default());
    let service = CommandService::new(store.clone(), withdrawal.clone());
    for (role, command, refusal) in [
        (
            Role::Moderator,
            notice(vec![notice_text("ko", "제목", "본문")]),
            CommandRefusal::Malformed,
        ),
        (
            Role::Moderator,
            OpsCommand::MaintenanceCancel {
                window_id: ACCOUNT,
                reason: ServiceReason::PlannedMaintenance,
            },
            CommandRefusal::Forbidden,
        ),
        (
            Role::Moderator,
            OpsCommand::SwitchSet {
                key: SwitchKey::Ads,
                enabled: false,
                revision: 0,
                reason: ServiceReason::AbuseMitigation,
            },
            CommandRefusal::Forbidden,
        ),
        (
            Role::Owner,
            OpsCommand::MaintenanceSchedule {
                window_id: ACCOUNT,
                starts_at: NOW,
                ends_at: NOW + 60,
                texts: vec![notice_text("en", "t", "b")],
                reason: ServiceReason::PlannedMaintenance,
            },
            CommandRefusal::Malformed,
        ),
    ] {
        assert_eq!(service.run(request(role, command)).await, Err(refusal));
    }
    assert!(store.applied.lock().unwrap().is_empty());
    service
        .run(request(
            Role::Moderator,
            notice(vec![notice_text("en", " Update ", "b")]),
        ))
        .await
        .unwrap();
    let applied = store.applied.lock().unwrap();
    let OpsCommand::NoticePublish { texts, .. } = &applied[0].request.command else {
        panic!("the notice reaches the store");
    };
    assert_eq!(texts[0].title, "Update");
    assert!(withdrawal.0.lock().unwrap().is_empty());
}

#[tokio::test]
async fn operations_access_keeps_sanctions_closed_and_carries_eight_language_notices() {
    let store = Store::answering(stored("notice_publish", CommandResult::Applied, true));
    let service = CommandService::new(store.clone(), Arc::new(Withdrawal::default()))
        .with_access(CommandAccess::Operations);
    let router =
        ops_router_with_commands(Arc::new(Idle), Arc::new(service), keys(), Arc::new(Clock));
    assert_eq!(
        send(
            &router,
            post(&body(Role::Owner, suspend(SanctionDuration::Days7)))
        )
        .await,
        (StatusCode::NOT_FOUND, json!({"code": "not_found"}))
    );
    assert!(store.applied.lock().unwrap().is_empty());
    let texts: Vec<_> = liar_ops_protocol::service::NOTICE_LOCALES
        .iter()
        .map(|locale| notice_text(locale, &"공".repeat(40), &"지".repeat(280)))
        .collect();
    let large = body(Role::Moderator, notice(texts));
    assert!(
        large.len() > 8 * 1024 && large.len() < 16 * 1024,
        "{}",
        large.len()
    );
    let (status, _) = send(&router, post(&large)).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(store.applied.lock().unwrap().len(), 1);
    let mut oversized = large.clone();
    oversized.extend(std::iter::repeat_n(b' ', 16 * 1024 - large.len() + 1));
    let (status, _) = send(&router, post(&oversized)).await;
    assert_eq!(status, StatusCode::PAYLOAD_TOO_LARGE);
}

#[derive(Default)]
struct Refresh(std::sync::atomic::AtomicUsize);
impl ServiceRefresh for Refresh {
    fn refresh(&self) -> CommandFuture<'_, ()> {
        self.0.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        Box::pin(async {})
    }
}

#[tokio::test]
async fn memory_is_read_again_only_after_an_operations_command_first_applies() {
    let publish = notice(vec![notice_text("en", "Update", "Body")]);
    let lift = OpsCommand::SanctionLift {
        sanction_id: ACCOUNT,
        reason: ReversalReason::AppealAccepted,
    };
    for (role, command, answer, refreshed) in [
        (
            Role::Moderator,
            publish.clone(),
            stored("notice_publish", CommandResult::Applied, true),
            1,
        ),
        // A retried key, nothing changed, or another kind of command leaves memory alone.
        (
            Role::Moderator,
            publish.clone(),
            stored("notice_publish", CommandResult::Applied, false),
            0,
        ),
        (
            Role::Moderator,
            publish.clone(),
            stored("notice_publish", CommandResult::Conflict, true),
            0,
        ),
        (
            Role::Owner,
            OpsCommand::SwitchSet {
                key: SwitchKey::Ads,
                enabled: false,
                revision: 0,
                reason: ServiceReason::AbuseMitigation,
            },
            stored("switch_set", CommandResult::Unchanged, true),
            0,
        ),
        (
            Role::Moderator,
            lift,
            stored("sanction_lift", CommandResult::Applied, true),
            0,
        ),
    ] {
        let refresh = Arc::new(Refresh::default());
        let service = CommandService::new(
            Store::answering(answer.clone()),
            Arc::new(Withdrawal::default()),
        )
        .with_refresh(refresh.clone());
        assert_eq!(
            service.run(request(role, command.clone())).await,
            Ok(answer.unwrap().receipt),
            "{}",
            command.kind()
        );
        assert_eq!(
            refresh.0.load(std::sync::atomic::Ordering::SeqCst),
            refreshed,
            "{}",
            command.kind()
        );
    }
}
