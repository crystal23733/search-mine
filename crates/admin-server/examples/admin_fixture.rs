//! Loopback-only fixture for the browser tests: the real operator API, a throwaway database
//! and a stand-in for Google. Production never contains the `/__fixture` routes.
#[path = "../tests/support/database.rs"]
mod database;

use axum::{
    Form, Json, Router,
    extract::{Path, Query, State},
    http::StatusCode,
    response::{Html, IntoResponse, Redirect, Response},
    routing::{get, post},
};
use database::Database;
use jsonwebtoken::{Algorithm, EncodingKey, Header};
use liar_admin_protocol::{
    Admission, Environment, LiveMatchKind, LiveRoom, LiveRoomPhase, LiveRooms, LiveSnapshot,
};
use liar_admin_server::{
    domain::{AdminError, DigestKeys, InvitationCode, pkce_challenge},
    http::{self, AdminConfig},
    infra::{GoogleEndpoints, GoogleOidc, PgReadModel, PgStore, WebauthnPasskeys},
    ports::{Clock, CommandSender, Delivery, LiveFeed, OperatorStore, PortFuture},
};
use liar_ops_protocol::{
    commands::{CommandReceipt, CommandRequest, CommandResult, OpsCommand, ReportResolution},
    live::{LiveMatch, LiveMatches, LiveSeat, SeatConnection},
    service::NoticeText,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::PgPool;
use std::{
    collections::HashMap,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicI64, Ordering},
    },
    time::{SystemTime, UNIX_EPOCH},
};
use url::Url;
use uuid::Uuid;
use zeroize::Zeroizing;

const ORIGIN: &str = "https://localhost:8444";
const LISTEN: &str = "127.0.0.1:3003";
const CLIENT: &str = "fixture-client";
const SECRET: &str = "fixture-secret";
const KEY: &[u8] = include_bytes!("../../server/tests/fixtures/auth/rsa-test-only.pem");
const KEYS: &str = include_str!("../../server/tests/fixtures/auth/jwks.json");

/// Real time plus the hours a test wants to skip.
#[derive(Default)]
struct FixtureClock(AtomicI64);
impl Clock for FixtureClock {
    fn now(&self) -> i64 {
        let real = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
        real.as_secs() as i64 + self.0.load(Ordering::SeqCst)
    }
}

/// The rooms and matches the stand-in holds in memory, as the game server would.
struct World {
    rooms: Vec<LiveRoom>,
    matches: Vec<LiveMatch>,
    voided: Vec<String>,
    /// Matches that ended on their own while an operator looked at them.
    ended: Vec<String>,
}
const PLAYING_ROOM: &str = "3d4e5f60-7182-4c93-8da4-b5c6d7e8f9a0";
const WAITING_ROOM: &str = "7a8b9c0d-1e2f-4a3b-8c4d-5e6f7a8b9c0d";
const RACE: &str = "9c2e71a0-1b2c-4d3e-8f40-5a6b7c4b7d93";
const DUEL: &str = "e41b09d3-2c3d-4e5f-8a6b-7c8d9e1f08ac";
impl World {
    fn new(player: Uuid, rival: Uuid) -> Self {
        let room = |id: &str, title: &str, members, phase, host: &str| LiveRoom {
            room_id: id.into(),
            public: true,
            title: title.into(),
            capacity: 4,
            members,
            phase,
            host_nickname: host.into(),
            closing: false,
        };
        let seat = |opened_safe, connection| LiveSeat {
            opened_safe,
            connection,
        };
        Self {
            rooms: vec![
                room(
                    PLAYING_ROOM,
                    "<b>주말 지뢰 모임</b>",
                    3,
                    LiveRoomPhase::Playing,
                    "밤하늘지뢰",
                ),
                room(
                    WAITING_ROOM,
                    "느림보 출입금지 방",
                    2,
                    LiveRoomPhase::Waiting,
                    "쿼카",
                ),
            ],
            matches: vec![
                LiveMatch {
                    match_id: RACE.into(),
                    kind: LiveMatchKind::Race,
                    elapsed_seconds: 192,
                    accounts: vec![Some(player.to_string()), None],
                    safe_cells: Some(381),
                    seats: vec![
                        seat(186, SeatConnection::Connected),
                        seat(143, SeatConnection::Reconnecting),
                    ],
                },
                LiveMatch {
                    match_id: DUEL.into(),
                    kind: LiveMatchKind::Duel,
                    elapsed_seconds: 107,
                    accounts: vec![Some(player.to_string()), Some(rival.to_string())],
                    safe_cells: Some(216),
                    seats: vec![
                        seat(72, SeatConnection::Connected),
                        seat(69, SeatConnection::Connected),
                    ],
                },
            ],
            voided: Vec::new(),
            ended: Vec::new(),
        }
    }

    /// Rooms without a round close at once; one with a round closes after it.
    fn close(&mut self, id: &str) -> CommandResult {
        let Some(index) = self.rooms.iter().position(|room| room.room_id == id) else {
            return CommandResult::NotFound;
        };
        let room = &mut self.rooms[index];
        if room.closing {
            return CommandResult::Unchanged;
        }
        if matches!(
            room.phase,
            LiveRoomPhase::Countdown | LiveRoomPhase::Playing
        ) {
            room.closing = true;
        } else {
            self.rooms.remove(index);
        }
        CommandResult::Applied
    }

    fn rename(&mut self, id: &str) -> CommandResult {
        match self.rooms.iter_mut().find(|room| room.room_id == id) {
            None => CommandResult::NotFound,
            Some(room) if room.title == room.host_nickname => CommandResult::Unchanged,
            Some(room) => {
                room.title = room.host_nickname.clone();
                CommandResult::Applied
            }
        }
    }

    fn void(&mut self, id: &str) -> CommandResult {
        if let Some(index) = self.matches.iter().position(|game| game.match_id == id) {
            self.matches.remove(index);
            self.voided.push(id.into());
            CommandResult::Applied
        } else if self.voided.iter().any(|voided| voided == id) {
            CommandResult::Unchanged
        } else if self.ended.iter().any(|ended| ended == id) {
            CommandResult::Conflict
        } else {
            CommandResult::NotFound
        }
    }
}

/// Stands in for the game server's private listener, which a browser test cannot start.
struct FixtureLive {
    up: AtomicBool,
    clock: Arc<FixtureClock>,
    world: Arc<Mutex<World>>,
}
impl FixtureLive {
    fn answer<T: Send + 'static>(&self, value: T) -> PortFuture<'_, T> {
        let up = self.up.load(Ordering::SeqCst);
        Box::pin(async move { up.then_some(value).ok_or(AdminError::LiveUnavailable) })
    }
}
impl LiveFeed for FixtureLive {
    fn snapshot(&self) -> PortFuture<'_, LiveSnapshot> {
        self.answer(LiveSnapshot {
            observed_at: self.clock.now(),
            ready: true,
            admission: Admission::Open,
            duel_matches: 1,
            bot_matches: 0,
            race_matches: 1,
            preparing_races: 0,
            connections: 5,
            connection_limit: 512,
            queued: 2,
            invite_rooms: 1,
            waiting_rooms: 1,
            playing_rooms: 1,
            ready_boards: 3,
            board_limit: 4,
        })
    }
    fn rooms(&self, _: Option<Uuid>) -> PortFuture<'_, LiveRooms> {
        let rooms = self.world.lock().unwrap().rooms.clone();
        self.answer(LiveRooms { rooms, next: None })
    }
    fn matches(&self, _: Option<Uuid>) -> PortFuture<'_, LiveMatches> {
        let matches = self.world.lock().unwrap().matches.clone();
        self.answer(LiveMatches {
            matches,
            next: None,
        })
    }
}

/// Stands in for the game server's command path: the same rows, one receipt per key, but none
/// of the game's memory. It writes with the fixture's own connection.
struct FixtureCommands {
    root: PgPool,
    receipts: Mutex<HashMap<Uuid, CommandReceipt>>,
    world: Arc<Mutex<World>>,
}
impl FixtureCommands {
    async fn apply(&self, request: CommandRequest) -> Result<Delivery, AdminError> {
        if let Some(receipt) = self.receipts.lock().unwrap().get(&request.command_key) {
            return Ok(Delivery::Done(receipt.clone()));
        }
        let actor = request.actor.operator_id;
        let key = request.command_key;
        let sanction = |kind: &'static str,
                        account: Uuid,
                        days: Option<u32>,
                        reason: &'static str| {
            sqlx::query_scalar::<_, Uuid>("INSERT INTO account_sanctions(account_id,kind,reason_code,starts_at,ends_at,issued_by_operator,issued_at,command_key) SELECT $1,$2,$3,now(),CASE WHEN $2='nickname_reset' THEN now() ELSE now()+$4*interval '1 day' END,$5,now(),$6 WHERE EXISTS (SELECT 1 FROM auth_accounts WHERE id=$1) RETURNING id")
                .bind(account)
                .bind(kind)
                .bind(reason)
                .bind(days.map(f64::from))
                .bind(actor)
                .bind(key)
                .fetch_optional(&self.root)
        };
        let fail = |_| AdminError::Unavailable;
        let marked = |row: Option<Uuid>| match row {
            Some(id) => (CommandResult::Applied, Some(id)),
            None => (CommandResult::Unchanged, None),
        };
        let (result, result_ref) = match request.command.clone() {
            OpsCommand::AccountSuspend { account_id, duration, reason } => marked(
                sanction("play_suspension", account_id, duration.days(), reason.as_str())
                    .await
                    .map_err(fail)?,
            ),
            OpsCommand::AccountExcludeRanking { account_id, duration, reason } => marked(
                sanction("ranking_exclusion", account_id, duration.days(), reason.as_str())
                    .await
                    .map_err(fail)?,
            ),
            OpsCommand::AccountResetNickname { account_id, reason } => {
                sqlx::query("UPDATE auth_accounts SET nickname=NULL WHERE id=$1")
                    .bind(account_id)
                    .execute(&self.root)
                    .await
                    .map_err(fail)?;
                marked(
                    sanction("nickname_reset", account_id, None, reason.as_str())
                        .await
                        .map_err(fail)?,
                )
            }
            OpsCommand::SanctionLift { sanction_id, reason } => marked(
                sqlx::query_scalar("UPDATE account_sanctions SET lifted_at=now(),lifted_by_operator=$2,lift_reason_code=$3 WHERE id=$1 AND kind<>'nickname_reset' AND lifted_at IS NULL AND (ends_at IS NULL OR ends_at>now()) RETURNING id")
                    .bind(sanction_id)
                    .bind(actor)
                    .bind(reason.as_str())
                    .fetch_optional(&self.root)
                    .await
                    .map_err(fail)?,
            ),
            OpsCommand::DailyInvalidate { completion_id, reason } => marked(
                sqlx::query_scalar("INSERT INTO daily_completion_invalidations(completion_id,reason_code,invalidated_at,invalidated_by_operator,command_key) VALUES($1,$2,now(),$3,$4) ON CONFLICT (completion_id) DO UPDATE SET reason_code=$2,invalidated_at=now(),invalidated_by_operator=$3,command_key=$4,restored_at=NULL,restored_by_operator=NULL,restore_reason_code=NULL WHERE daily_completion_invalidations.restored_at IS NOT NULL RETURNING completion_id")
                    .bind(completion_id)
                    .bind(reason.as_str())
                    .bind(actor)
                    .bind(key)
                    .fetch_optional(&self.root)
                    .await
                    .map_err(fail)?,
            ),
            OpsCommand::DailyRestore { completion_id, reason } => marked(
                sqlx::query_scalar("UPDATE daily_completion_invalidations SET restored_at=now(),restored_by_operator=$2,restore_reason_code=$3 WHERE completion_id=$1 AND restored_at IS NULL RETURNING completion_id")
                    .bind(completion_id)
                    .bind(actor)
                    .bind(reason.as_str())
                    .fetch_optional(&self.root)
                    .await
                    .map_err(fail)?,
            ),
            // The game server's limits and overlap checks are left to its own tests; here a
            // reused id is the only conflict.
            OpsCommand::NoticePublish { notice_id, notice_kind, starts_at, ends_at, texts, reason } => {
                self.notice(notice_id, notice_kind.as_str(), starts_at, ends_at, &texts, reason.as_str(), actor, key)
                    .await?
            }
            OpsCommand::MaintenanceSchedule { window_id, starts_at, ends_at, texts, reason } => {
                let made = self
                    .notice(window_id, "maintenance", None, ends_at, &texts, reason.as_str(), actor, key)
                    .await?;
                if made.0 == CommandResult::Applied {
                    sqlx::query("INSERT INTO maintenance_windows(id,notice_id,starts_at,ends_at,reason_code,created_by_operator,command_key) VALUES($1,$1,to_timestamp($2),to_timestamp($3),$4,$5,$6)")
                        .bind(window_id)
                        .bind(starts_at as f64)
                        .bind(ends_at as f64)
                        .bind(reason.as_str())
                        .bind(actor)
                        .bind(key)
                        .execute(&self.root)
                        .await
                        .map_err(fail)?;
                }
                made
            }
            OpsCommand::NoticeWithdraw { notice_id, reason } => {
                let done: Option<Uuid> = sqlx::query_scalar("UPDATE service_notices SET withdrawn_at=now(),withdrawn_by_operator=$2,withdraw_reason_code=$3 WHERE id=$1 AND kind<>'maintenance' AND withdrawn_at IS NULL AND ends_at>now() RETURNING id")
                    .bind(notice_id)
                    .bind(actor)
                    .bind(reason.as_str())
                    .fetch_optional(&self.root)
                    .await
                    .map_err(fail)?;
                (if done.is_some() { CommandResult::Applied } else { CommandResult::Unchanged }, Some(notice_id))
            }
            OpsCommand::MaintenanceCancel { window_id, reason } => {
                self.close(window_id, reason.as_str(), actor, true).await?
            }
            OpsCommand::MaintenanceEndNow { window_id, reason } => {
                self.close(window_id, reason.as_str(), actor, false).await?
            }
            OpsCommand::SwitchSet { key: switch, enabled, revision, reason } => {
                let (current, stored): (bool, i64) = sqlx::query_as("SELECT enabled,revision FROM service_switches WHERE key=$1")
                    .bind(switch.as_str())
                    .fetch_one(&self.root)
                    .await
                    .map_err(fail)?;
                let result = if stored != revision {
                    CommandResult::Conflict
                } else if current == enabled {
                    CommandResult::Unchanged
                } else {
                    sqlx::query("UPDATE service_switches SET enabled=$2,revision=revision+1,reason_code=$3,updated_by_operator=$4,updated_at=now() WHERE key=$1")
                        .bind(switch.as_str())
                        .bind(enabled)
                        .bind(reason.as_str())
                        .bind(actor)
                        .execute(&self.root)
                        .await
                        .map_err(fail)?;
                    CommandResult::Applied
                };
                (result, None)
            }
            // The game server's checks on the measure are left to its own tests.
            OpsCommand::ReportResolve { report_id, resolution } => {
                let (status, sanction) = match resolution {
                    ReportResolution::Dismissed { .. } => ("dismissed", None),
                    ReportResolution::Actioned { sanction_id, .. } => ("actioned", sanction_id),
                };
                marked(
                    sqlx::query_scalar("UPDATE player_reports SET status=$2,resolved_at=now(),resolved_by_operator=$3,sanction_id=$4,resolution_reason=$5 WHERE id=$1 AND status='open' RETURNING id")
                        .bind(report_id)
                        .bind(status)
                        .bind(actor)
                        .bind(sanction)
                        .bind(resolution.reason())
                        .fetch_optional(&self.root)
                        .await
                        .map_err(fail)?,
                )
            }
            OpsCommand::RoomClose { room_id, .. } => {
                let result = self.world.lock().unwrap().close(&room_id.to_string());
                (result, Some(room_id))
            }
            OpsCommand::RoomResetName { room_id, .. } => {
                let result = self.world.lock().unwrap().rename(&room_id.to_string());
                (result, Some(room_id))
            }
            OpsCommand::MatchVoid { match_id, .. } => {
                let result = self.world.lock().unwrap().void(&match_id.to_string());
                (result, (result != CommandResult::NotFound).then_some(match_id))
            }
        };
        let receipt = CommandReceipt {
            command_key: key,
            kind: request.command.kind().into(),
            result,
            result_ref,
            accepted_at: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_secs() as i64,
        };
        self.receipts.lock().unwrap().insert(key, receipt.clone());
        Ok(Delivery::Done(receipt))
    }
}
impl FixtureCommands {
    #[allow(clippy::too_many_arguments)]
    async fn notice(
        &self,
        id: Uuid,
        kind: &str,
        starts_at: Option<i64>,
        ends_at: i64,
        texts: &[NoticeText],
        reason: &str,
        actor: Uuid,
        key: Uuid,
    ) -> Result<(CommandResult, Option<Uuid>), AdminError> {
        let fail = |_| AdminError::Unavailable;
        let made: Option<Uuid> = sqlx::query_scalar("INSERT INTO service_notices(id,kind,starts_at,ends_at,reason_code,created_by_operator,command_key) VALUES($1,$2,COALESCE(to_timestamp($3),now()),to_timestamp($4),$5,$6,$7) ON CONFLICT DO NOTHING RETURNING id")
            .bind(id)
            .bind(kind)
            .bind(starts_at.map(|at| at as f64))
            .bind(ends_at as f64)
            .bind(reason)
            .bind(actor)
            .bind(key)
            .fetch_optional(&self.root)
            .await
            .map_err(fail)?;
        if made.is_none() {
            return Ok((CommandResult::Conflict, None));
        }
        for text in texts {
            sqlx::query(
                "INSERT INTO service_notice_texts(notice_id,locale,title,body) VALUES($1,$2,$3,$4)",
            )
            .bind(id)
            .bind(&text.locale)
            .bind(&text.title)
            .bind(&text.body)
            .execute(&self.root)
            .await
            .map_err(fail)?;
        }
        Ok((CommandResult::Applied, Some(id)))
    }

    /// Cancels a window not yet started, or ends one under way, and its notice with it.
    async fn close(
        &self,
        id: Uuid,
        reason: &str,
        actor: Uuid,
        cancel: bool,
    ) -> Result<(CommandResult, Option<Uuid>), AdminError> {
        let fail = |_| AdminError::Unavailable;
        let closed: Option<Uuid> = sqlx::query_scalar("UPDATE maintenance_windows SET cancelled_at=CASE WHEN $4 THEN now() END,ended_early_at=CASE WHEN $4 THEN NULL ELSE now() END,ends_at=CASE WHEN $4 THEN ends_at ELSE now() END,closed_by_operator=$2,close_reason_code=$3 WHERE id=$1 AND cancelled_at IS NULL AND ended_early_at IS NULL AND CASE WHEN $4 THEN starts_at>now() ELSE starts_at<=now() AND ends_at>now() END RETURNING id")
            .bind(id)
            .bind(actor)
            .bind(reason)
            .bind(cancel)
            .fetch_optional(&self.root)
            .await
            .map_err(fail)?;
        if closed.is_none() {
            return Ok((CommandResult::Unchanged, Some(id)));
        }
        sqlx::query("UPDATE service_notices SET withdrawn_at=CASE WHEN $4 THEN now() END,withdrawn_by_operator=CASE WHEN $4 THEN $2 END,withdraw_reason_code=CASE WHEN $4 THEN $3 END,ends_at=CASE WHEN $4 THEN ends_at ELSE now() END WHERE id=$1")
            .bind(id)
            .bind(actor)
            .bind(reason)
            .bind(cancel)
            .execute(&self.root)
            .await
            .map_err(fail)?;
        Ok((CommandResult::Applied, Some(id)))
    }
}
impl CommandSender for FixtureCommands {
    fn send(&self, request: CommandRequest) -> PortFuture<'_, Delivery> {
        Box::pin(self.apply(request))
    }
    fn receipt(&self, key: Uuid) -> PortFuture<'_, Option<CommandReceipt>> {
        let found = self.receipts.lock().unwrap().get(&key).cloned();
        Box::pin(async move { Ok(found) })
    }
}

/// Finished games the read screens show. The seed and replay markers must never reach a page.
async fn seed(root: &PgPool) -> (Uuid, Uuid) {
    let player = Uuid::new_v4();
    let rival = Uuid::new_v4();
    let rude = Uuid::new_v4();
    let statements = format!(
        "INSERT INTO service_recovery_control SELECT true,'active',oid::bigint,'public'::regnamespace::oid::bigint,gen_random_uuid(),0 FROM pg_database WHERE datname=current_database();
        INSERT INTO auth_accounts(id,nickname,created_at,last_seen_at) VALUES('{player}','밤하늘지뢰','2026-09-03T15:59:59Z',now()),('{rival}','쿼카','2026-10-01T00:00:00Z',now()),('{rude}','초보는나가라','2026-10-02T00:00:00Z',now());
        INSERT INTO player_reports(id,reporter_account_id,target_account_id,context_kind,context_id,reason_code,reported_text,created_at) VALUES
            (gen_random_uuid(),'{rival}','{rude}','match','0a1b2c3d-4e5f-4a6b-8c7d-9e0f1a2b3c4d','offensive_nickname','초보는나가라',now()-interval '41 hours'),
            (gen_random_uuid(),'{player}','{rival}','room','{WAITING_ROOM}','offensive_room_name','느림보 출입금지 방',now()-interval '26 hours'),
            (gen_random_uuid(),'{player}','{rude}','match','1b2c3d4e-5f60-4b7c-9d8e-0f1a2b3c4d5e','abusive_play',NULL,now()-interval '3 hours');
        INSERT INTO online_match_results(id,rules_hash,secret_seed,end_elapsed_ms,reason,recorded_at,seed_expires_at,retention_started_at,room_id,participant_count) VALUES
            ('0a1b2c3d-4e5f-4a6b-8c7d-9e0f1a2b3c4d',repeat('a',64),decode('5ec2e75eed5ec2e7','hex'),61000,'clear',now()-interval '1 hour',now()+interval '1 hour',now()-interval '1 hour',NULL,2),
            ('1b2c3d4e-5f60-4b7c-9d8e-0f1a2b3c4d5e',repeat('a',64),decode('5ec2e75eed5ec2e7','hex'),312000,'clear',now()-interval '2 hours',now()+interval '1 hour',now()-interval '2 hours','{rival}',3);
        INSERT INTO online_match_players(match_id,seat,account_id,is_bot,outcome,opened_safe,mistakes,accusations,correct_accusations,participant_count,rank) VALUES
            ('0a1b2c3d-4e5f-4a6b-8c7d-9e0f1a2b3c4d',0,'{player}',false,'win',201,1,2,1,2,NULL),
            ('0a1b2c3d-4e5f-4a6b-8c7d-9e0f1a2b3c4d',1,'{rival}',false,'loss',143,2,1,0,2,NULL),
            ('1b2c3d4e-5f60-4b7c-9d8e-0f1a2b3c4d5e',0,'{player}',false,'win',186,0,0,0,3,1),
            ('1b2c3d4e-5f60-4b7c-9d8e-0f1a2b3c4d5e',1,NULL,true,'loss',90,1,0,0,3,2),
            ('1b2c3d4e-5f60-4b7c-9d8e-0f1a2b3c4d5e',2,'{rival}',false,'loss',90,1,0,0,3,2);
        INSERT INTO daily_definitions SELECT to_char(d,'YYYY-MM-DD')||':v1:'||repeat('b',64),d,1,'{{}}',d::timestamp AT TIME ZONE 'UTC',(d::timestamp AT TIME ZONE 'UTC')+interval '604800 seconds' FROM (SELECT (now() AT TIME ZONE 'UTC')::date AS d) x;
        INSERT INTO daily_completions(id,account_id,daily_id,attempt_id,replay_digest,opened_safe,mistakes,replayed_elapsed_ms,completed_at,replay_json,replay_expires_at,record_expires_at,verified_elapsed_ms)
            SELECT gen_random_uuid(),'{player}',d.id,gen_random_uuid(),decode(repeat('d16e57d1',8),'hex'),200,1,83456,t,'{{\"marker\":\"replay-marker\"}}',t+interval '604800 seconds',t+interval '7776000 seconds',83456
            FROM daily_definitions d, (SELECT date_trunc('second',now())-interval '10 minutes' AS t) x;
        INSERT INTO ops_job_runs(job,step,outcome,result_code,started_at,finished_at) VALUES
            ('backup','backup_create','succeeded','ok',now()-interval '1 hour',now()-interval '59 minutes'),
            ('metrics','cycle','failed','pg_timeout',now()-interval '10 minutes',now()-interval '10 minutes');
        INSERT INTO product_metric_aggregates(metric,period,computed_at,observed_through,expires_at,complete,participants,repeat_accounts,human_participations,bot_participations)
            VALUES('weekly_nsm',DATE '2026-12-14',extract(epoch from now())::bigint,extract(epoch from now())::bigint,253402300799,false,412,120,900,138);
        INSERT INTO product_metric_aggregates(metric,period,computed_at,observed_through,expires_at,complete,sample_size,retained)
            VALUES('d7','2026-12-13',extract(epoch from now())::bigint,extract(epoch from now())::bigint,253402300799,true,86,27);"
    );
    sqlx::raw_sql(sqlx::AssertSqlSafe(statements))
        .execute(root)
        .await
        .unwrap();
    (player, rival)
}
/// The match ends on its own, as one can while an operator types its ID.
async fn end_match(State(fixture): Shared, Path(id): Path<String>) -> StatusCode {
    let mut world = fixture.live.world.lock().unwrap();
    let before = world.matches.len();
    world.matches.retain(|game| game.match_id != id);
    if world.matches.len() == before {
        return StatusCode::NOT_FOUND;
    }
    world.ended.push(id);
    StatusCode::NO_CONTENT
}

async fn live_switch(State(fixture): Shared, Path(state): Path<String>) -> StatusCode {
    fixture.live.up.store(state == "up", Ordering::SeqCst);
    StatusCode::NO_CONTENT
}

#[derive(Clone, Serialize, Deserialize)]
struct Consent {
    redirect_uri: String,
    state: String,
    nonce: String,
    code_challenge: String,
    scope: String,
}
struct Fixture {
    clock: Arc<FixtureClock>,
    live: Arc<FixtureLive>,
    store: Arc<PgStore>,
    consents: Mutex<HashMap<String, Consent>>,
    /// Single-use codes with the account that was chosen.
    codes: Mutex<HashMap<String, (Consent, String)>>,
}
type Shared = State<Arc<Fixture>>;

async fn consent(State(fixture): Shared, Query(consent): Query<Consent>) -> Response {
    if consent.scope != "openid" {
        return (StatusCode::BAD_REQUEST, "unexpected scope").into_response();
    }
    let id = Uuid::new_v4().to_string();
    fixture.consents.lock().unwrap().insert(id.clone(), consent);
    Html(format!(
        r#"<!doctype html><html lang="en"><title>Fixture provider</title><h1>Fixture provider</h1>
<form action="/__fixture/google/approve"><input type="hidden" name="consent" value="{id}">
<label>Account <input name="subject" required></label><button>Allow</button></form>
<a href="/__fixture/google/cancel?consent={id}">Cancel</a></html>"#
    ))
    .into_response()
}

#[derive(Deserialize)]
struct Answer {
    consent: String,
    subject: Option<String>,
}
async fn answer(
    State(fixture): Shared,
    Path(action): Path<String>,
    Query(answer): Query<Answer>,
) -> Response {
    let consent = fixture.consents.lock().unwrap().remove(&answer.consent);
    let Some(consent) = consent else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let mut back = Url::parse(&consent.redirect_uri).unwrap();
    back.query_pairs_mut().append_pair("state", &consent.state);
    match (action.as_str(), answer.subject) {
        ("approve", Some(subject)) => {
            let code = Uuid::new_v4().to_string();
            back.query_pairs_mut().append_pair("code", &code);
            let mut codes = fixture.codes.lock().unwrap();
            codes.insert(code, (consent, subject));
        }
        _ => {
            back.query_pairs_mut().append_pair("error", "access_denied");
        }
    }
    Redirect::to(back.as_str()).into_response()
}

async fn token(State(fixture): Shared, Form(form): Form<HashMap<String, String>>) -> Response {
    let field = |name: &str| form.get(name).map(String::as_str).unwrap_or_default();
    let found = fixture.codes.lock().unwrap().remove(field("code"));
    let refused = StatusCode::BAD_REQUEST.into_response();
    let Some((consent, subject)) = found else {
        return refused;
    };
    if field("client_id") != CLIENT
        || field("client_secret") != SECRET
        || field("redirect_uri") != consent.redirect_uri
        || pkce_challenge(field("code_verifier")) != consent.code_challenge
    {
        return refused;
    }
    let now = fixture.clock.now();
    let claims = json!({"iss": "https://accounts.google.com", "aud": CLIENT, "sub": subject,
        "nonce": consent.nonce, "iat": now, "exp": now + 3600});
    let mut header = Header::new(Algorithm::RS256);
    header.kid = Some("fixture-1".into());
    let key = EncodingKey::from_rsa_pem(KEY).unwrap();
    let id_token = jsonwebtoken::encode(&header, &claims, &key).unwrap();
    Json(json!({"id_token": id_token, "access_token": "unused"})).into_response()
}

async fn keys() -> Json<Value> {
    Json(serde_json::from_str(KEYS).unwrap())
}
async fn advance(State(fixture): Shared, Path(seconds): Path<i64>) -> StatusCode {
    fixture.clock.0.fetch_add(seconds, Ordering::SeqCst);
    StatusCode::NO_CONTENT
}
/// What the host tool does; refused once an active owner exists.
async fn bootstrap(State(fixture): Shared) -> Result<String, StatusCode> {
    let code = InvitationCode::generate().unwrap();
    fixture
        .store
        .bootstrap(code.hash(), fixture.clock.now())
        .await
        .map(|_| code.expose().to_string())
        .map_err(|_| StatusCode::CONFLICT)
}

#[tokio::main]
async fn main() {
    let Database {
        name,
        root,
        serving,
        reads,
    } = Database::create("admin_browser").await;
    let (player, rival) = seed(&root).await;
    let world = Arc::new(Mutex::new(World::new(player, rival)));
    let commands = Arc::new(FixtureCommands {
        root: root.clone(),
        receipts: Mutex::default(),
        world: world.clone(),
    });
    let clock = Arc::new(FixtureClock::default());
    let live = Arc::new(FixtureLive {
        up: AtomicBool::new(true),
        clock: clock.clone(),
        world,
    });
    let store = Arc::new(PgStore::new(serving));
    let reads = Arc::new(PgReadModel::new(reads));
    let provider = Url::parse(&format!("http://{LISTEN}")).unwrap();
    let oidc = GoogleOidc::new(
        CLIENT.into(),
        Zeroizing::new(SECRET.into()),
        Url::parse(&format!("{ORIGIN}/api/auth/google/callback")).unwrap(),
        GoogleEndpoints {
            authorize: Url::parse(&format!("{ORIGIN}/__fixture/google")).unwrap(),
            token: provider.join("/__fixture/token").unwrap(),
            keys: provider.join("/__fixture/keys").unwrap(),
        },
    )
    .unwrap();
    let api = http::router(
        store.clone(),
        http::GamePorts {
            model: reads.clone(),
            live: live.clone(),
            commands,
        },
        Arc::new(oidc),
        Arc::new(WebauthnPasskeys::new(&Url::parse(ORIGIN).unwrap()).unwrap()),
        clock.clone(),
        DigestKeys::new(1, vec![(1, [7; 32])]).unwrap(),
        AdminConfig {
            origin: ORIGIN.into(),
            environment: Environment::Staging,
        },
    );
    let fixture = Router::new()
        .route("/__fixture/ready", get(async || "test-only"))
        .route("/__fixture/google", get(consent))
        .route("/__fixture/google/{action}", get(answer))
        .route("/__fixture/token", post(token))
        .route("/__fixture/keys", get(keys))
        .route("/__fixture/clock/{seconds}", post(advance))
        .route("/__fixture/bootstrap", post(bootstrap))
        .route("/__fixture/live/{state}", post(live_switch))
        .route("/__fixture/matches/{id}/end", post(end_match))
        .with_state(Arc::new(Fixture {
            clock,
            live,
            store: store.clone(),
            consents: Mutex::default(),
            codes: Mutex::default(),
        }));
    let listener = tokio::net::TcpListener::bind(LISTEN).await.unwrap();
    #[cfg(unix)]
    let mut terminate =
        tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()).unwrap();
    let terminated = async move {
        #[cfg(unix)]
        terminate.recv().await;
        #[cfg(not(unix))]
        std::future::pending::<()>().await;
    };
    axum::serve(listener, api.merge(fixture))
        .with_graceful_shutdown(async move {
            tokio::select! {
                _ = tokio::signal::ctrl_c() => {},
                () = terminated => {},
            }
        })
        .await
        .unwrap();
    store.close().await;
    reads.close().await;
    root.close().await;
    database::drop(&name).await;
}
