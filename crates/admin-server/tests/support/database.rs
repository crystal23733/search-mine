//! One throwaway PostgreSQL database, migrated and granted the way production is.
use sqlx::{AssertSqlSafe, Connection, PgConnection, PgPool, postgres::PgPoolOptions};
use std::path::Path;
use url::Url;
use uuid::Uuid;

pub struct Database {
    pub name: String,
    /// Superuser connection for setup and assertions; the application never uses it.
    pub root: PgPool,
    /// Every request runs with the restricted roles that production uses.
    pub serving: PgPool,
    pub reads: PgPool,
}

fn server() -> String {
    std::env::var("DATABASE_URL").expect("DATABASE_URL is required")
}

impl Database {
    pub async fn create(prefix: &str) -> Self {
        let server = server();
        let name = format!("{prefix}_{}", Uuid::new_v4().simple());
        let mut connection = PgConnection::connect(&server).await.unwrap();
        let mut statements = ["liar_app", "liar_admin_auth", "liar_admin_read"]
            .map(|role| format!("DO $$BEGIN CREATE ROLE {role} NOLOGIN; EXCEPTION WHEN duplicate_object OR unique_violation THEN NULL; END$$"))
            .to_vec();
        statements.push(format!("CREATE DATABASE {name}"));
        for statement in statements {
            sqlx::raw_sql(AssertSqlSafe(statement))
                .execute(&mut connection)
                .await
                .unwrap();
        }
        let mut url = Url::parse(&server).unwrap();
        url.set_path(&name);
        let root = PgPoolOptions::new()
            .max_connections(2)
            .connect(url.as_str())
            .await
            .unwrap();
        let repository = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        sqlx::migrate::Migrator::new(repository.join("migrations"))
            .await
            .unwrap()
            .run(&root)
            .await
            .unwrap();
        for file in ["deploy/serving-grants.sql", "deploy/admin/admin-grants.sql"] {
            let grants = std::fs::read_to_string(repository.join(file)).unwrap();
            sqlx::raw_sql(AssertSqlSafe(grants))
                .execute(&root)
                .await
                .unwrap();
        }
        Self {
            serving: restricted(&url, "SET ROLE liar_admin_auth", 4).await,
            reads: restricted(&url, "SET ROLE liar_admin_read", 3).await,
            name,
            root,
        }
    }
}

async fn restricted(url: &Url, role: &'static str, connections: u32) -> PgPool {
    PgPoolOptions::new()
        .max_connections(connections)
        .after_connect(move |connection, _| {
            Box::pin(async move {
                sqlx::query(role).execute(connection).await?;
                Ok(())
            })
        })
        .connect(url.as_str())
        .await
        .unwrap()
}

/// Close the pools first; this ends any connection that is still open.
pub async fn drop(name: &str) {
    let mut connection = PgConnection::connect(&server()).await.unwrap();
    sqlx::raw_sql(AssertSqlSafe(format!("DROP DATABASE {name} WITH (FORCE)")))
        .execute(&mut connection)
        .await
        .unwrap();
}
