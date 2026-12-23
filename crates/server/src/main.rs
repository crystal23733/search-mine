use liar_server::admission::{
    PgServiceSource, ServiceControl, disabled_service_status_router, service_status_router,
};
use liar_server::auth::*;
use liar_server::consent::*;
use liar_server::daily::*;
use liar_server::events::{
    AggregationMaintenance, EventRetentionMaintenance, OptionalEventAuthentication,
    PgAggregateRetention, PgAggregateStore, PgEventRetention, PgMetricReader,
    PgOptionalEventRetention, PgOptionalEventStore, PgSourceRetention,
    disabled_optional_event_router, optional_event_router,
};
use liar_server::lobby::*;
use liar_server::me::*;
use liar_server::online::*;
use liar_server::operations::{
    CommandAccess, CommandService, JobKind, JobReporter, JobRunStore, LiveSource,
    PgCommandRetention, PgCommands, PgJobRuns, RuntimeLive, load_ops_config, ops_router,
    ops_router_with_commands,
};
use liar_server::reports::{PgReportStore, ReportAuthentication, ReportService, report_router};
use liar_server::results::*;
use liar_server::sanctions::{PgSanctionGate, SanctionGate};
use sqlx::postgres::PgPoolOptions;
use std::sync::Arc;
use std::{env, time::Duration};

type ServerResult = Result<(), Box<dyn std::error::Error>>;

fn main() -> ServerResult {
    run(serve())
}

fn run(server: impl std::future::Future<Output = ServerResult>) -> ServerResult {
    let runtime = tokio::runtime::Runtime::new()?;
    let result = runtime.block_on(server);
    if result.is_err() {
        // Fatal process exit must not wait for already started CPU work.
        runtime.shutdown_background();
    } else {
        // Storage and HTTP have drained; bound remaining CPU worker cleanup.
        runtime.shutdown_timeout(Duration::from_secs(2));
    }
    result
}

fn shutdown_signal() -> std::io::Result<impl std::future::Future<Output = ()>> {
    #[cfg(unix)]
    let mut interrupt = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::interrupt())?;
    #[cfg(unix)]
    let mut terminate = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())?;
    Ok(async move {
        #[cfg(unix)]
        tokio::select! {
            _ = interrupt.recv() => {},
            _ = terminate.recv() => {},
        }
        #[cfg(not(unix))]
        {
            let _ = tokio::signal::ctrl_c().await;
        }
    })
}

#[cfg(test)]
#[path = "../tests/unit/server_runtime.rs"]
mod tests;

async fn serve() -> ServerResult {
    let database_url = env::var("DATABASE_URL").ok();
    let pool = database_url
        .as_deref()
        .map(|url| {
            PgPoolOptions::new()
                .max_connections(5)
                .acquire_timeout(Duration::from_secs(1))
                .connect_lazy(url)
        })
        .transpose()
        .map_err(|_| "Database configuration is invalid")?;
    let config = load_auth_config(|name| env::var(name).ok(), read_private_key)
        .map_err(|_| "Authentication configuration is invalid")?;
    if let Some(pool) = &pool {
        liar_server::recovery::ensure_serving(pool)
            .await
            .map_err(|_| "Database is quarantined or unverified")?;
    }
    let ops = load_ops_config(|name| env::var(name).ok())
        .map_err(|_| "Operations listener configuration is invalid")?;
    let mut result_owner = None;
    let mut lifecycle = None;
    let mut live: Option<Arc<dyn LiveSource>> = None;
    let mut commands: Option<Arc<CommandService>> = None;
    let auth = if let Some(config) = config {
        let online = load_online_config(|name| env::var(name).ok())
            .map_err(|_| "Online limits are invalid")?;
        let lobby_config = load_lobby_config(|name| env::var(name).ok())
            .map_err(|_| "Lobby limits are invalid")?;
        let result_config = load_result_config(|name| env::var(name).ok())
            .map_err(|_| "Result limits are invalid")?;
        let daily_config = load_daily_config(|name| env::var(name).ok())
            .map_err(|_| "Daily limits are invalid")?;
        let daily_authorities = AuthorityRegistry::new(daily_config.authorities)
            .map_err(|_| "Daily capacity is invalid")?;
        let me_workers = MeWorkers::default();
        let me_authorities =
            AuthorityRegistry::new(64).map_err(|_| "My info capacity is invalid")?;
        let result_authorities = AuthorityRegistry::new(result_config.authorities)
            .map_err(|_| "Result capacity is invalid")?;
        let authorities =
            AuthorityRegistry::new(online.connections).map_err(|_| "Online capacity is invalid")?;
        let lobby_authorities = AuthorityRegistry::new(lobby_config.authorities)
            .map_err(|_| "Lobby capacity is invalid")?;
        let clock = Arc::new(SystemMatchClock::default());
        let auth_clock = Arc::new(SystemAuthClock);
        let daily_tickets = Arc::new(
            DailyTicketRegistry::new(daily_config.tickets, daily_authorities, clock.clone())
                .map_err(|_| "Daily tickets are invalid")?,
        );
        let origin = config.security.origin().to_string();
        let auth_pool = pool.clone().ok_or("Authentication requires a database")?;
        // Every way into play asks this one gate; there is no path without it.
        let gate: Arc<dyn SanctionGate> = Arc::new(PgSanctionGate::new(auth_pool.clone()));
        let writer = PgJournalRuntime::claim(auth_pool.clone(), auth_clock.clone())
            .await
            .map_err(|_| "Online storage ownership unavailable")?;
        liar_server::recovery::ensure_serving(&auth_pool)
            .await
            .map_err(|_| "Database is quarantined or unverified")?;
        // Read before serving, so a window under way is enforced from the first request.
        let control = ServiceControl::load(
            Arc::new(PgServiceSource::new(auth_pool.clone())),
            auth_clock.clone(),
        )
        .await
        .map_err(|_| "Service state unavailable")?
        // Reports are taken in under the same policy setting as the commands that handle them.
        .taking_reports(
            ops.as_ref()
                .is_some_and(|ops| ops.commands == CommandAccess::All),
        );
        let store = PgAuthStore::new(auth_pool.clone());
        tokio::spawn(async move {
            let clock = SystemAuthClock;
            let mut interval = tokio::time::interval(Duration::from_secs(60));
            loop {
                interval.tick().await;
                let _ = store.cleanup(clock.now()).await;
            }
        });
        result_owner = Some(writer.health());
        let writer = Arc::new(writer);
        PgMetricReader::new(auth_pool.clone(), auth_clock.clone())
            .initialize()
            .await
            .map_err(|_| "Metric collection initialization failed")?;
        let maintenance_pool = PgPoolOptions::new()
            .max_connections(2)
            .acquire_timeout(Duration::from_secs(1))
            .connect_lazy(
                database_url
                    .as_deref()
                    .ok_or("Maintenance requires a database")?,
            )
            .map_err(|_| "Maintenance database configuration is invalid")?;
        let job_runs: Arc<dyn JobRunStore> = Arc::new(PgJobRuns::new(maintenance_pool.clone()));
        let reporter =
            |job, step| JobReporter::new(job_runs.clone(), auth_clock.clone(), job, step);
        for maintenance in [
            EventRetentionMaintenance::new(Arc::new(PgEventRetention::new(
                maintenance_pool.clone(),
                auth_clock.clone(),
            ))),
            EventRetentionMaintenance::optional(Arc::new(PgOptionalEventRetention::new(
                maintenance_pool.clone(),
                auth_clock.clone(),
            ))),
            EventRetentionMaintenance::anonymous(Arc::new(PgAggregateRetention::new(
                maintenance_pool.clone(),
                auth_clock.clone(),
            ))),
            EventRetentionMaintenance::source(Arc::new(PgSourceRetention::new(
                maintenance_pool.clone(),
                auth_clock.clone(),
            ))),
            EventRetentionMaintenance::commands(Arc::new(PgCommandRetention::new(
                maintenance_pool.clone(),
            ))),
        ] {
            let step = maintenance.component();
            tokio::spawn(
                maintenance
                    .with_reporter(reporter(JobKind::Retention, step))
                    .run(),
            );
        }
        tokio::spawn(
            AggregationMaintenance::new(
                Arc::new(PgAggregateStore::new(maintenance_pool, auth_clock.clone())),
                auth_clock.clone(),
            )
            .with_reporter(reporter(JobKind::Metrics, "aggregation"))
            .run(),
        );
        let registry = MatchRegistry::new(
            online.limits,
            clock,
            auth_clock.clone(),
            authorities.clone(),
            writer.clone(),
        )
        .map_err(|_| "Online initialization failed")?;
        let runtime = config
            .initialize_with_invalidations(
                auth_pool.clone(),
                Arc::new(CombinedSessionInvalidator::new(
                    Arc::new(CombinedSessionInvalidator::new(
                        authorities,
                        lobby_authorities.clone(),
                    )),
                    Arc::new(CombinedSessionInvalidator::new(
                        result_authorities.clone(),
                        Arc::new(CombinedSessionInvalidator::new(
                            me_authorities.clone(),
                            daily_tickets.clone(),
                        )),
                    )),
                )),
            )
            .map_err(|_| "Authentication initialization failed")?;
        let sessions = Arc::new(PgSessionReader::new(
            runtime.store.clone(),
            auth_clock.clone(),
        ));
        let connection_slots = ConnectionSlots::new(online.connections)
            .map_err(|_| "Online connection limits are invalid")?;
        let boards = Arc::new(
            BoardPool::start(
                liar_core::rules::RulesSnapshot::bundled(),
                lobby_config.board_capacity,
                lobby_config.board_workers,
                Arc::new(OsSeedSource),
            )
            .map_err(|_| "Board pool initialization failed")?,
        );
        let service = LobbyService::new_with_round_connections(
            lobby_config.limits,
            boards.clone(),
            Arc::new(CoreMatchPreparer),
            Arc::new(OsRoomCodeSource),
            LobbyMatchServices {
                registry: registry.clone(),
                bots: BotExecutor::new(lobby_config.bot_workers, Arc::new(CoreBotFactory))
                    .map_err(|_| "Bot initialization failed")?,
                journal: writer.clone(),
                admission: Arc::new(control.clone()),
            },
            LobbyAuthentication {
                authorities: lobby_authorities,
                clock: auth_clock.clone(),
            },
            connection_slots.clone(),
        )
        .map_err(|_| "Lobby initialization failed")?;
        lifecycle = Some((service.clone(), registry.clone()));
        if ops
            .as_ref()
            .is_some_and(|ops| ops.commands != CommandAccess::Disabled)
        {
            // Its own two connections, so operator commands never wait on or hold game ones.
            let command_pool = PgPoolOptions::new()
                .max_connections(2)
                .acquire_timeout(Duration::from_secs(1))
                .connect_lazy(
                    database_url
                        .as_deref()
                        .ok_or("Operator commands require a database")?,
                )
                .map_err(|_| "Operator command database configuration is invalid")?;
            commands = Some(Arc::new(
                CommandService::new(Arc::new(PgCommands::new(command_pool)), service.clone())
                    .with_rooms(service.clone())
                    .with_matches(registry.clone())
                    .with_access(
                        ops.as_ref()
                            .map_or(CommandAccess::Disabled, |ops| ops.commands),
                    )
                    .with_refresh(Arc::new(control.clone())),
            ));
        }
        live = Some(Arc::new(RuntimeLive {
            lobby: service.clone(),
            registry: registry.clone(),
            boards,
            connections: connection_slots.clone(),
            connection_limit: online.connections,
            owner: result_owner.clone(),
            clock: auth_clock.clone(),
            admission: Arc::new(control.clone()),
        }));
        let reports = if control.takes_reports() {
            Some(
                report_router(
                    Arc::new(ReportService::new(
                        Arc::new(PgReportStore::new(auth_pool.clone())),
                        service.clone(),
                        gate.clone(),
                        Arc::new(control.clone()),
                    )),
                    sessions.clone(),
                    runtime.security.clone(),
                    ReportAuthentication {
                        authorities: result_authorities.clone(),
                        clock: auth_clock.clone(),
                    },
                    4,
                )
                .map_err(|_| "Report HTTP initialization failed")?,
            )
        } else {
            None
        };
        let lobby = lobby_router(
            service,
            sessions.clone(),
            runtime.security.clone(),
            gate.clone(),
            lobby_config.requests,
        )
        .map_err(|_| "Lobby HTTP initialization failed")?;
        let results = result_router(
            Arc::new(PgResultReader::new(auth_pool.clone(), auth_clock.clone())),
            sessions.clone(),
            runtime.security.clone(),
            ResultAuthentication {
                authorities: result_authorities,
                clock: auth_clock.clone(),
            },
            result_config.requests,
        )
        .map_err(|_| "Result HTTP initialization failed")?;
        let me = me_router(
            Arc::new(PgMeReader::with_workers(
                auth_pool.clone(),
                auth_clock.clone(),
                me_workers.clone(),
            )),
            sessions.clone(),
            runtime.security.clone(),
            MeAuthentication {
                authorities: me_authorities.clone(),
                clock: auth_clock.clone(),
                workers: me_workers,
            },
            4,
        )
        .map_err(|_| "My info HTTP initialization failed")?;
        let consent = consent_router(
            Arc::new(PgConsentStore::new(auth_pool.clone(), auth_clock.clone())),
            Arc::new(
                GoogleConsentVerifier::from_provider(env::var("LIAR_CMP_PROVIDER").ok().as_deref())
                    .map_err(|_| "Consent provider is invalid")?,
            ),
            sessions.clone(),
            runtime.security.clone(),
            ConsentAuthentication {
                authorities: me_authorities.clone(),
                clock: auth_clock.clone(),
            },
            4,
        )
        .map_err(|_| "Consent HTTP initialization failed")?;
        let optional_events = optional_event_router(
            Arc::new(PgOptionalEventStore::new(
                auth_pool.clone(),
                auth_clock.clone(),
            )),
            sessions.clone(),
            runtime.security.clone(),
            OptionalEventAuthentication {
                authorities: me_authorities,
                clock: auth_clock.clone(),
            },
            4,
        )
        .map_err(|_| "Optional event HTTP initialization failed")?;
        let daily_repository = Arc::new(PgDailyRepository::new(auth_pool, auth_clock.clone()));
        let daily_workers = BoundedReplayVerifier::new(Arc::new(NativeReplayVerifier));
        let rankings = daily_rankings_router(
            daily_repository.clone(),
            daily_workers.clone(),
            auth_clock.clone(),
            runtime.security.clone(),
        );
        let daily = daily_router(
            daily_repository,
            daily_workers,
            sessions.clone(),
            runtime.security.clone(),
            DailyAuthentication::new(daily_tickets, auth_clock),
            DailyGates {
                sanctions: gate,
                admission: Arc::new(control.clone()),
            },
            daily_config.requests,
        )
        .map_err(|_| "Daily HTTP initialization failed")?;
        let ws = websocket_router_with_slots(&origin, sessions, registry, connection_slots)
            .map_err(|_| "WebSocket initialization failed")?;
        tokio::spawn(runtime.maintenance);
        runtime
            .router
            .merge(ws)
            .merge(lobby)
            .merge(results)
            .merge(me)
            .merge(consent)
            .merge(optional_events)
            .merge(daily)
            .merge(rankings)
            .merge(service_status_router(control))
            .merge(reports.unwrap_or_default())
    } else {
        disabled_auth_router()
            .merge(disabled_lobby_router())
            .merge(disabled_result_router())
            .merge(disabled_me_router())
            .merge(disabled_consent_router())
            .merge(disabled_optional_event_router())
            .merge(disabled_daily_router())
            .merge(disabled_service_status_router())
    };
    // Install process signals before accepting requests; setup failure follows the fatal exit path.
    let shutdown = shutdown_signal().map_err(|_| "OS shutdown handler unavailable")?;
    let bind = env::var("LIAR_BIND").unwrap_or_else(|_| "127.0.0.1:3000".into());
    let listener = tokio::net::TcpListener::bind(bind)
        .await
        .map_err(|_| "Server bind failed")?;
    if let Some(ops) = ops {
        let source = live.ok_or("Operations listener requires the online service")?;
        // A name only the ops network resolves, so nothing on the public side can reach it.
        let listener = tokio::net::TcpListener::bind(&ops.bind)
            .await
            .map_err(|_| "Operations listener bind failed")?;
        let router = match commands {
            Some(commands) => ops_router_with_commands(
                source,
                commands,
                Arc::new(ops.keys),
                Arc::new(SystemAuthClock),
            ),
            None if ops.commands != CommandAccess::Disabled => {
                return Err("Operator commands require the online service".into());
            }
            None => ops_router(source, Arc::new(ops.keys), Arc::new(SystemAuthClock)),
        };
        tokio::spawn(async move { axum::serve(listener, router).await });
    }
    let registry = lifecycle.as_ref().map(|(_, registry)| registry.clone());
    let app = liar_server::app_with_lifecycle(pool, auth, result_owner.clone(), registry);
    let (stop, stopped) = tokio::sync::oneshot::channel();
    run_with_result_owner(
        result_owner,
        serve_until_shutdown(shutdown, drain_online(lifecycle), stop, async move {
            axum::serve(listener, app)
                .with_graceful_shutdown(async {
                    let _ = stopped.await;
                })
                .await
        }),
    )
    .await
    .map_err(|_| "Online storage ownership lost")??;
    Ok(())
}

async fn drain_online(
    lifecycle: Option<(Arc<LobbyService>, Arc<MatchRegistry>)>,
) -> Result<(), &'static str> {
    if let Some((lobby, registry)) = lifecycle {
        lobby
            .begin_drain()
            .map_err(|_| "Admission drain unavailable")?;
        loop {
            if registry.drained().map_err(|_| "Match drain failed")? && lobby.admissions_drained() {
                break;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    }
    Ok(())
}

async fn serve_until_shutdown(
    signal: impl std::future::Future<Output = ()>,
    drain: impl std::future::Future<Output = Result<(), &'static str>>,
    stop: tokio::sync::oneshot::Sender<()>,
    server: impl std::future::Future<Output = std::io::Result<()>>,
) -> Result<(), &'static str> {
    tokio::pin!(server);
    tokio::select! {
        biased;
        result = &mut server => return result.map_err(|_| "HTTP server failed"),
        () = signal => {},
    }
    tokio::select! {
        biased;
        result = &mut server => {
            result.map_err(|_| "HTTP server failed")?;
            return Err("HTTP server stopped before drain");
        },
        result = tokio::time::timeout(Duration::from_secs(300), drain) => {
            result.map_err(|_| "Online drain timed out")??;
        },
    }
    stop.send(()).map_err(|_| "HTTP shutdown unavailable")?;
    tokio::time::timeout(Duration::from_secs(5), server)
        .await
        .map_err(|_| "HTTP shutdown timed out")?
        .map_err(|_| "HTTP server failed")
}
