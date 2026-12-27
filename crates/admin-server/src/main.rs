//! Composition root of the operator API.
use liar_admin_server::{
    application::{keep_retention, settle_unconfirmed},
    config::{ProcessSettings, ServerConfig},
    http,
    infra::{
        HttpCommands, HttpLiveFeed, PgReadModel, PgStore, SystemClock, WebauthnPasskeys, connect,
        connect_reads,
    },
    ports::{Clock, CommandSender, LiveFeed, NoCommands, NoLiveFeed},
};
use std::sync::Arc;

type Failure = Box<dyn std::error::Error>;

#[tokio::main]
async fn main() -> Result<(), Failure> {
    let config = ServerConfig::load(&ProcessSettings)?;
    let store = Arc::new(PgStore::new(
        connect(&config.database_url).map_err(|_| "Operator database URL is invalid")?,
    ));
    let reads = Arc::new(PgReadModel::new(
        connect_reads(&config.read_database_url).map_err(|_| "Read database URL is invalid")?,
    ));
    let passkeys =
        WebauthnPasskeys::new(&config.origin).map_err(|_| "Passkey origin is invalid")?;
    let shutdown = shutdown_signal()?;
    let listener = tokio::net::TcpListener::bind(&config.bind)
        .await
        .map_err(|_| "Operator API could not bind its address")?;
    let (live, commands): (Arc<dyn LiveFeed>, Arc<dyn CommandSender>) = match config.ops {
        Some((url, keys)) => {
            let keys = Arc::new(keys);
            (
                Arc::new(
                    HttpLiveFeed::new(url.clone(), keys.clone(), Arc::new(SystemClock))
                        .map_err(|_| "Game server client is unavailable")?,
                ),
                Arc::new(
                    HttpCommands::new(url, keys, Arc::new(SystemClock))
                        .map_err(|_| "Game server client is unavailable")?,
                ),
            )
        }
        None => (Arc::new(NoLiveFeed), Arc::new(NoCommands)),
    };
    // Commands whose result was never written are asked about once, without delaying the start.
    let settling = {
        let (store, commands) = (store.clone(), commands.clone());
        tokio::spawn(async move {
            let _ = settle_unconfirmed(&*store, &*commands, SystemClock.now()).await;
        })
    };
    let retention = tokio::spawn(keep_retention(store.clone()));
    let app = http::router(
        store.clone(),
        http::GamePorts {
            model: reads.clone(),
            live,
            commands,
        },
        Arc::new(passkeys),
        Arc::new(SystemClock),
        config.http,
    );
    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown)
        .await?;
    settling.abort();
    retention.abort();
    reads.close().await;
    store.close().await;
    Ok(())
}

fn shutdown_signal() -> std::io::Result<impl Future<Output = ()> + Send + 'static> {
    #[cfg(unix)]
    let mut terminate = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())?;
    Ok(async move {
        #[cfg(unix)]
        tokio::select! {
            _ = tokio::signal::ctrl_c() => {},
            _ = terminate.recv() => {},
        }
        #[cfg(not(unix))]
        let _ = tokio::signal::ctrl_c().await;
    })
}
