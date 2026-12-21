//! Host-only command that prints a single-use code for the first owner. There is no web path
//! to it, and it refuses to run once an active owner exists.
use liar_admin_server::{
    config::{ProcessSettings, database_url},
    domain::{AdminError, BOOTSTRAP_LIFETIME, InvitationCode},
    infra::{PgStore, SystemClock, connect},
    ports::{Clock, OperatorStore},
};

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let pool = connect(&database_url(&ProcessSettings)?)
        .map_err(|_| "Operator database URL is invalid")?;
    let store = PgStore::new(pool);
    let code = InvitationCode::generate().map_err(|_| "Random source is unavailable")?;
    let issued = store.bootstrap(code.hash(), SystemClock.now()).await;
    store.close().await;
    match issued {
        Ok(_) => {
            println!("{}", code.expose().as_str());
            eprintln!(
                "Valid for {} minutes and one enrollment. Earlier bootstrap codes no longer work.",
                BOOTSTRAP_LIFETIME / 60
            );
            Ok(())
        }
        Err(AdminError::Conflict) => {
            Err("An active owner already exists; invite operators from the console".into())
        }
        Err(_) => Err("Operator database is unavailable".into()),
    }
}
