//! Loopback-only browser fixture. Production never selects these provider proofs or clock controls.
use axum::{
    Json, Router,
    extract::Path,
    http::StatusCode,
    response::IntoResponse,
    routing::{get, post},
};
use liar_core::{
    board::{Cell, CellId},
    generator::{BoardGenerator, GenerationBudget},
    rules::RulesSnapshot,
};
use liar_server::auth::*;
use liar_server::consent::*;
use liar_server::daily::*;
use liar_server::events::{
    OptionalEventAuthentication, PgOptionalEventStore, optional_event_router,
};
use liar_server::me::*;
use liar_server::results::{PgResultReader, ResultAuthentication, result_router};
use liar_server::sanctions::PgSanctionGate;
use liar_server::{lobby::*, online::*};
use sqlx::postgres::PgPoolOptions;
use std::sync::{
    Arc,
    atomic::{AtomicI64, AtomicU64, Ordering},
};
use zeroize::Zeroizing;

const ORIGIN: &str = "https://localhost:8443";
struct Clock {
    auth: AtomicI64,
    game: AtomicU64,
    live: Option<SystemMatchClock>,
}
impl AuthClock for Clock {
    fn now(&self) -> i64 {
        if self.live.is_some() {
            return SystemAuthClock.now();
        }
        self.auth.load(Ordering::SeqCst)
    }
}
impl MatchClock for Clock {
    fn now_ms(&self) -> u64 {
        if let Some(clock) = &self.live {
            return clock.now_ms();
        }
        self.game.load(Ordering::SeqCst)
    }
}
struct Seed(u64);
impl SeedSource for Seed {
    fn seed(&self) -> Result<[u8; 8], liar_protocol::online::OnlineError> {
        Ok(self.0.to_le_bytes())
    }
}
struct Providers {
    origin: String,
    playtest: bool,
}
impl OAuthProvider for Providers {
    fn available(&self, _: Provider) -> bool {
        true
    }
    fn authorize(&self, provider: Provider, auth: &Authorization) -> Result<String, AuthError> {
        let endpoint = match provider {
            Provider::Google => "https://accounts.google.com/o/oauth2/v2/auth",
            Provider::Apple => "https://appleid.apple.com/auth/authorize",
            Provider::Kakao => "https://kauth.kakao.com/oauth/authorize",
            Provider::Naver => "https://nid.naver.com/oauth2.0/authorize",
        };
        let mut url = url::Url::parse(endpoint).map_err(|_| AuthError::Invalid)?;
        url.query_pairs_mut()
            .append_pair("state", &auth.state.expose())
            .append_pair("nonce", &auth.nonce.expose())
            .append_pair(
                "redirect_uri",
                &format!("{}/api/v1/auth/{}/callback", self.origin, provider.as_str()),
            );
        if self.playtest {
            url.query_pairs_mut()
                .append_pair("lan_test_code", &format!("fixture-{}", auth.id));
        }
        Ok(url.into())
    }
    async fn exchange(
        &self,
        transaction: &AuthTransaction,
        _: &SecretToken,
        code: &str,
        _: Option<&[u8]>,
        _: i64,
    ) -> Result<VerifiedIdentity, AuthError> {
        let subject = code.strip_prefix("fixture-").ok_or(AuthError::Invalid)?;
        let subject = if self.playtest {
            if subject != transaction.id.to_string() {
                return Err(AuthError::Invalid);
            }
            transaction
                .browser_hash
                .iter()
                .map(|byte| format!("{byte:02x}"))
                .collect()
        } else {
            uuid::Uuid::parse_str(subject).map_err(|_| AuthError::Invalid)?;
            subject.to_owned()
        };
        Ok(VerifiedIdentity {
            subject: Zeroizing::new(subject.clone()),
            apple_refresh: (transaction.provider == Provider::Apple)
                .then(|| Zeroizing::new(format!("fixture-refresh-{subject}"))),
        })
    }
}
impl AppleProvider for Providers {
    async fn notification(&self, _: &str, _: i64) -> Result<AppleNotification, AuthError> {
        Err(AuthError::Unavailable)
    }
    async fn revoke_apple(&self, _: &str, _: i64) -> Result<(), AuthError> {
        Err(AuthError::Unavailable)
    }
    async fn check_apple(&self, _: &str, _: i64) -> Result<AppleCredentialStatus, AuthError> {
        Err(AuthError::Unavailable)
    }
}
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Advance {
    seconds: u16,
}
/// Test-only stand-in for the operator console: suspends or lifts the one account that has
/// this nickname, the way the game server's command path records it.
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Suspension {
    nickname: String,
    days: Option<u16>,
    lift: bool,
}
/// Test-only stand-in for the operator console's notice, maintenance and switch commands:
/// writes what the game server's command path would and reloads the service state.
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields, tag = "kind", rename_all = "snake_case")]
enum ServiceFixture {
    Reset,
    Notice { minutes: u16 },
    Maintenance { starts_in: u16, minutes: u16 },
    Switch { key: String, enabled: bool },
}
async fn service_fixture(
    pool: &sqlx::PgPool,
    now: i64,
    change: ServiceFixture,
) -> Result<(), sqlx::Error> {
    let mut tx = pool.begin().await?;
    // The game reads rows that end after the database's clock and shows them by the fixture's,
    // so an end must be later than both.
    let database: i64 = sqlx::query_scalar("SELECT extract(epoch FROM now())::bigint")
        .fetch_one(&mut *tx)
        .await?;
    let floor = now.max(database);
    match change {
        ServiceFixture::Reset => {
            sqlx::query("DELETE FROM service_notices")
                .execute(&mut *tx)
                .await?;
            sqlx::query("UPDATE service_switches SET enabled=true,revision=revision+1,reason_code=NULL,updated_by_operator=NULL,updated_at=NULL")
                .execute(&mut *tx)
                .await?;
        }
        ServiceFixture::Notice { minutes } => {
            let id = uuid::Uuid::new_v4();
            sqlx::query("INSERT INTO service_notices (id,kind,starts_at,ends_at,reason_code,created_by_operator,command_key) VALUES ($1,'incident',to_timestamp($2::double precision),to_timestamp($3::double precision),'incident_response',gen_random_uuid(),gen_random_uuid())")
                .bind(id)
                .bind(now as f64)
                .bind((floor + i64::from(minutes) * 60) as f64)
                .execute(&mut *tx)
                .await?;
            sqlx::query("INSERT INTO service_notice_texts (notice_id,locale,title,body) VALUES ($1,'en','Rooms are slow','We are on it.'),($1,'ko','방이 느립니다','확인 중입니다.')")
                .bind(id)
                .execute(&mut *tx)
                .await?;
        }
        ServiceFixture::Maintenance { starts_in, minutes } => {
            let (notice, starts) = (uuid::Uuid::new_v4(), now + i64::from(starts_in));
            let ends = starts.max(floor) + i64::from(minutes) * 60;
            sqlx::query("INSERT INTO service_notices (id,kind,starts_at,ends_at,reason_code,created_by_operator,command_key) VALUES ($1,'maintenance',to_timestamp($2::double precision),to_timestamp($3::double precision),'planned_maintenance',gen_random_uuid(),gen_random_uuid())")
                .bind(notice)
                .bind(now as f64)
                .bind(ends as f64)
                .execute(&mut *tx)
                .await?;
            sqlx::query("INSERT INTO service_notice_texts (notice_id,locale,title,body) VALUES ($1,'en','Maintenance','Back soon.')")
                .bind(notice)
                .execute(&mut *tx)
                .await?;
            sqlx::query("INSERT INTO maintenance_windows (id,notice_id,starts_at,ends_at,reason_code,created_by_operator,command_key) VALUES (gen_random_uuid(),$1,to_timestamp($2::double precision),to_timestamp($3::double precision),'planned_maintenance',gen_random_uuid(),gen_random_uuid())")
                .bind(notice)
                .bind(starts as f64)
                .bind(ends as f64)
                .execute(&mut *tx)
                .await?;
        }
        ServiceFixture::Switch { key, enabled } => {
            sqlx::query("UPDATE service_switches SET enabled=$2,revision=revision+1,reason_code='incident_response',updated_by_operator=gen_random_uuid(),updated_at=now() WHERE key=$1")
                .bind(key)
                .bind(enabled)
                .execute(&mut *tx)
                .await?;
        }
    }
    tx.commit().await
}
#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let playtest = std::env::args().nth(1).as_deref() == Some("--playtest");
    let origin = if playtest {
        std::env::var("LIAR_PLAYTEST_ORIGIN")?
    } else {
        ORIGIN.to_owned()
    };
    let pool = PgPoolOptions::new()
        .max_connections(8)
        .connect(&std::env::var("DATABASE_URL")?)
        .await?;
    // Migrations run before this process. The serving fixture uses the production adapters.
    let keys: [u8; 96] = if playtest {
        std::fs::read(std::env::var("LIAR_PLAYTEST_KEYS")?)?
            .try_into()
            .map_err(|_| "Invalid playtest key file")?
    } else {
        [[46; 32], [47; 32], [48; 32]].concat().try_into().unwrap()
    };
    let vault = Arc::new(AeadVault::new(1, vec![(1, keys[..32].try_into()?)]).expect("test vault"));
    let sockets = AuthorityRegistry::new(32).map_err(|_| "fixture sockets")?;
    let authorities = AuthorityRegistry::new(32).map_err(|_| "fixture lobby authorities")?;
    let result_authorities =
        AuthorityRegistry::new(32).map_err(|_| "fixture result authorities")?;
    let me_workers = MeWorkers::default();
    let me_authorities = AuthorityRegistry::new(64).map_err(|_| "My info capacity is invalid")?;
    let daily_authorities = AuthorityRegistry::new(32).map_err(|_| "fixture daily authorities")?;
    let initial_utc: i64 = std::env::var("LIAR_FIXTURE_UTC")
        .unwrap_or_else(|_| "1800000000".into())
        .parse()?;
    if !(0..=253402300799).contains(&initial_utc) {
        return Err("fixture UTC out of range".into());
    }
    let clock = Arc::new(Clock {
        auth: AtomicI64::new(initial_utc),
        game: AtomicU64::new(0),
        live: playtest.then(SystemMatchClock::default),
    });
    let daily_tickets = Arc::new(
        DailyTicketRegistry::new(64, daily_authorities, clock.clone())
            .map_err(|_| "fixture daily tickets")?,
    );
    let store = PgAuthStore::with_vault(pool.clone(), vault.clone()).with_invalidations(Arc::new(
        CombinedSessionInvalidator::new(
            Arc::new(CombinedSessionInvalidator::new(
                sockets.clone(),
                authorities.clone(),
            )),
            Arc::new(CombinedSessionInvalidator::new(
                result_authorities.clone(),
                Arc::new(CombinedSessionInvalidator::new(
                    me_authorities.clone(),
                    daily_tickets.clone(),
                )),
            )),
        ),
    ));
    let service = AuthService::new(
        store.clone(),
        vault,
        DigestKeys::new(1, vec![(1, keys[32..64].try_into()?)]).expect("test digests"),
    );
    let security = Arc::new(
        BrowserSecurity::new(&origin, keys[64..].try_into()?).map_err(|_| "fixture origin")?,
    );
    let writer = PgJournalRuntime::claim(pool.clone(), clock.clone())
        .await
        .map_err(|_| "fixture storage ownership")?;
    let owner = writer.health();
    let writer = Arc::new(writer);
    let registry = MatchRegistry::new(
        MatchLimits {
            matches: 16,
            mailbox: 32,
            outgoing: 64,
            proof_workers: 1,
        },
        clock.clone(),
        clock.clone(),
        sockets,
        writer.clone(),
    )
    .map_err(|_| "fixture registry")?;
    let sessions = Arc::new(PgSessionReader::new(store, clock.clone()));
    let (rules, seeds) = board_source(playtest)?;
    let connection_slots = ConnectionSlots::new(32).map_err(|_| "fixture WebSocket slots")?;
    let admission = liar_server::admission::ServiceControl::load(
        Arc::new(liar_server::admission::PgServiceSource::new(pool.clone())),
        clock.clone(),
    )
    .await
    .map_err(|_| "fixture service state")?
    // The browser tests exercise reports, as a server with the policy setting on would.
    .taking_reports(true);
    let lobby = LobbyService::new_with_round_connections(
        LobbyLimits {
            capacity: 32,
            workers: 2,
        },
        Arc::new(BoardPool::start(rules, 4, 1, seeds).map_err(|_| "fixture board pool")?),
        Arc::new(CoreMatchPreparer),
        Arc::new(OsRoomCodeSource),
        LobbyMatchServices {
            registry: registry.clone(),
            bots: BotExecutor::new(2, Arc::new(CoreBotFactory)).map_err(|_| "fixture bots")?,
            journal: writer.clone(),
            admission: Arc::new(admission.clone()),
        },
        LobbyAuthentication {
            authorities,
            clock: clock.clone(),
        },
        connection_slots.clone(),
    )
    .map_err(|_| "fixture lobby")?;
    let advance_clock = clock.clone();
    let probe_registry = registry.clone();
    let result_fixture_pool = pool.clone();
    let persisted_fixture_pool = pool.clone();
    let clock_probe = clock.clone();
    let sanction_fixture_pool = pool.clone();
    let service_fixture_pool = pool.clone();
    let service_fixture_clock = clock.clone();
    let service_fixture_control = admission.clone();
    let daily_repository = Arc::new(PgDailyRepository::new(pool.clone(), clock.clone()));
    let daily_workers = BoundedReplayVerifier::new(Arc::new(NativeReplayVerifier));
    let rankings = daily_rankings_router(
        daily_repository.clone(),
        daily_workers.clone(),
        clock.clone(),
        security.clone(),
    );
    let reports = liar_server::reports::report_router(
        Arc::new(liar_server::reports::ReportService::new(
            Arc::new(liar_server::reports::PgReportStore::new(pool.clone())),
            lobby.clone(),
            Arc::new(PgSanctionGate::new(pool.clone())),
            Arc::new(admission.clone()),
        )),
        sessions.clone(),
        security.clone(),
        ResultAuthentication {
            authorities: result_authorities.clone(),
            clock: clock.clone(),
        },
        4,
    )
    .map_err(|_| "fixture report HTTP")?;
    let providers = Providers {
        origin: origin.clone(),
        playtest,
    };
    let router = account_auth_router(service, providers, security.clone(), clock.clone())
        .merge(reports)
        .merge(
            lobby_router(
                lobby,
                sessions.clone(),
                security.clone(),
                Arc::new(PgSanctionGate::new(pool.clone())),
                16,
            )
            .map_err(|_| "fixture lobby HTTP")?,
        )
        .merge(
            result_router(
                Arc::new(PgResultReader::new(pool.clone(), clock.clone())),
                sessions.clone(),
                security.clone(),
                ResultAuthentication {
                    authorities: result_authorities,
                    clock: clock.clone(),
                },
                16,
            )
            .map_err(|_| "fixture result HTTP")?,
        )
        .merge(
            me_router(
                Arc::new(PgMeReader::with_workers(
                    pool.clone(),
                    clock.clone(),
                    me_workers.clone(),
                )),
                sessions.clone(),
                security.clone(),
                MeAuthentication {
                    authorities: me_authorities.clone(),
                    clock: clock.clone(),
                    workers: me_workers,
                },
                4,
            )
            .map_err(|_| "fixture my info HTTP")?,
        )
        .merge(
            consent_router(
                Arc::new(PgConsentStore::new(pool.clone(), clock.clone())),
                Arc::new(DisabledConsentVerifier),
                sessions.clone(),
                security.clone(),
                ConsentAuthentication {
                    authorities: me_authorities.clone(),
                    clock: clock.clone(),
                },
                4,
            )
            .map_err(|_| "fixture consent HTTP")?,
        )
        .merge(
            optional_event_router(
                Arc::new(PgOptionalEventStore::new(pool.clone(), clock.clone())),
                sessions.clone(),
                security.clone(),
                OptionalEventAuthentication {
                    authorities: me_authorities,
                    clock: clock.clone(),
                },
                4,
            )
            .map_err(|_| "fixture optional event HTTP")?,
        )
        .merge(
            daily_router(
                daily_repository,
                daily_workers,
                sessions.clone(),
                security,
                DailyAuthentication::new(daily_tickets, clock.clone()),
                liar_server::daily::DailyGates {
                    sanctions: Arc::new(PgSanctionGate::new(pool.clone())),
                    admission: Arc::new(admission.clone()),
                },
                4,
            )
            .map_err(|_| "fixture daily HTTP")?,
        )
        .merge(rankings)
        .merge(liar_server::admission::service_status_router(admission))
        .merge(
            websocket_router_with_slots(&origin, sessions, registry, connection_slots)
                .map_err(|_| "fixture WebSocket")?,
        );
    let router = if playtest {
        router
    } else {
        router.merge(
            Router::new()
                .route("/__fixture/ready", get(|| async { "test-only" }))
                .route("/__fixture/clock",get(move || {let clock=clock_probe.clone();async move {Json(serde_json::json!({"utc":clock.now()}))}}))
                .route("/__fixture/persisted/{id}",get(move |Path(id):Path<String>| {
                    let pool=persisted_fixture_pool.clone();
                    async move {
                        let Ok(id)=uuid::Uuid::parse_str(&id) else {return StatusCode::BAD_REQUEST.into_response();};
                        let result=sqlx::query_scalar::<_,String>("SELECT jsonb_build_object('active_count',(SELECT count(*) FROM online_active_matches WHERE id=$1),'result_count',(SELECT count(*) FROM online_match_results WHERE id=$1),'retention_started_at',extract(epoch FROM r.retention_started_at)::bigint,'recorded_at',extract(epoch FROM r.recorded_at)::bigint,'seed_absent',r.secret_seed IS NULL,'end_elapsed_ms',r.end_elapsed_ms,'reason',r.reason,'unknown_players',(SELECT count(*) FROM online_match_players WHERE match_id=$1 AND opened_safe IS NULL AND mistakes IS NULL AND accusations IS NULL AND correct_accusations IS NULL))::text FROM online_match_results r WHERE r.id=$1")
                            .bind(id).fetch_optional(&pool).await;
                        match result {Ok(Some(row))=>match serde_json::from_str::<serde_json::Value>(&row) {Ok(value)=>Json(value).into_response(),Err(_)=>StatusCode::SERVICE_UNAVAILABLE.into_response()},Ok(None)=>StatusCode::NOT_FOUND.into_response(),Err(_)=>StatusCode::SERVICE_UNAVAILABLE.into_response()}
                    }
                }))
                .route(
                    "/__fixture/result/{id}/unknown",
                    post(move |Path(id): Path<String>| {
                        let pool = result_fixture_pool.clone();
                        async move {
                            let Ok(id) = uuid::Uuid::parse_str(&id) else { return StatusCode::BAD_REQUEST; };
                            // Contract fixture only: this does not simulate a process restart.
                            let seeded = async {
                                let mut tx = pool.begin().await?;
                                let changed = sqlx::query("UPDATE online_match_results SET reason='server_failure',end_elapsed_ms=NULL,secret_seed=NULL WHERE id=$1").bind(id).execute(&mut *tx).await?;
                                if changed.rows_affected() == 0 { return Ok::<_,sqlx::Error>(false); }
                                sqlx::query("UPDATE online_match_players SET outcome='abort',opened_safe=NULL,mistakes=NULL,accusations=NULL,correct_accusations=NULL WHERE match_id=$1").bind(id).execute(&mut *tx).await?;
                                tx.commit().await?;
                                Ok(true)
                            }.await;
                            match seeded { Ok(true) => StatusCode::OK, Ok(false) => StatusCode::NOT_FOUND, Err(_) => StatusCode::SERVICE_UNAVAILABLE }
                        }
                    }),
                )
                .route(
                    "/__fixture/match/{id}",
                    get(move |Path(id): Path<String>| {
                        let registry = probe_registry.clone();
                        async move {
                            let Ok(id) = uuid::Uuid::parse_str(&id) else {
                                return StatusCode::BAD_REQUEST;
                            };
                            if registry.by_id(id).is_ok() {
                                StatusCode::OK
                            } else {
                                StatusCode::NOT_FOUND
                            }
                        }
                    }),
                )
                .route(
                    "/__fixture/suspension",
                    post(move |Json(body): Json<Suspension>| {
                        let pool = sanction_fixture_pool.clone();
                        async move {
                            let changed = if body.lift {
                                sqlx::query("WITH target AS (SELECT id FROM auth_accounts WHERE nickname=$1) UPDATE account_sanctions SET lifted_at=now(),lifted_by_operator=gen_random_uuid(),lift_reason_code='early_release' WHERE account_id=(SELECT id FROM target) AND (SELECT count(*) FROM target)=1 AND kind='play_suspension' AND lifted_at IS NULL")
                                    .bind(&body.nickname)
                                    .execute(&pool)
                                    .await
                            } else {
                                sqlx::query("WITH target AS (SELECT id FROM auth_accounts WHERE nickname=$1) INSERT INTO account_sanctions (account_id,kind,reason_code,starts_at,ends_at,issued_by_operator,issued_at,command_key) SELECT id,'play_suspension','abusive_play',now(),now()+make_interval(days=>$2),gen_random_uuid(),now(),gen_random_uuid() FROM target WHERE (SELECT count(*) FROM target)=1")
                                    .bind(&body.nickname)
                                    .bind(body.days.map(i32::from))
                                    .execute(&pool)
                                    .await
                            };
                            match changed {
                                Ok(done) if done.rows_affected() > 0 => StatusCode::OK,
                                Ok(_) => StatusCode::NOT_FOUND,
                                Err(_) => StatusCode::SERVICE_UNAVAILABLE,
                            }
                        }
                    }),
                )
                .route(
                    "/__fixture/service",
                    post(move |Json(change): Json<ServiceFixture>| {
                        let (pool, clock, control) = (
                            service_fixture_pool.clone(),
                            service_fixture_clock.clone(),
                            service_fixture_control.clone(),
                        );
                        async move {
                            match service_fixture(&pool, clock.now(), change).await {
                                Ok(()) if control.refresh().await => StatusCode::OK,
                                _ => StatusCode::SERVICE_UNAVAILABLE,
                            }
                        }
                    }),
                )
                .route(
                    "/__fixture/advance",
                    post(move |Json(body): Json<Advance>| {
                        let clock = advance_clock.clone();
                        async move {
                            clock
                                .auth
                                .fetch_add(i64::from(body.seconds.min(3600)), Ordering::SeqCst);
                            clock.game.fetch_add(
                                u64::from(body.seconds.min(3600)) * 1000,
                                Ordering::SeqCst,
                            );
                            "advanced"
                        }
                    }),
                ),
        )
    };
    let listener = tokio::net::TcpListener::bind("127.0.0.1:3001").await?;
    run_with_result_owner(
        Some(owner),
        async move { axum::serve(listener, router).await },
    )
    .await
    .map_err(|_| "fixture storage ownership lost")??;
    Ok(())
}

fn board_source(
    playtest: bool,
) -> Result<(RulesSnapshot, Arc<dyn SeedSource>), Box<dyn std::error::Error>> {
    if playtest {
        return Ok((RulesSnapshot::bundled(), Arc::new(OsSeedSource)));
    }
    // A small certified board makes browser inputs deterministic; production keeps bundled rules.
    let mut rules = RulesSnapshot::bundled().rules;
    rules.width = 3;
    rules.height = 3;
    rules.mines = 2;
    rules.gauge_capacity = 1;
    let rules = RulesSnapshot::from_rules(rules).map_err(|_| "fixture rules")?;
    let seed = (0..64)
        .find(|&seed| {
            BoardGenerator::generate(rules.rules.board_spec(), seed, GenerationBudget::default())
                .is_ok_and(|g| {
                    g.board.cell(CellId(5)) == Some(Cell::Mine)
                        && g.board.cell(CellId(7)) == Some(Cell::Mine)
                })
        })
        .ok_or("fixture seed")?;
    Ok((rules, Arc::new(Seed(seed))))
}
