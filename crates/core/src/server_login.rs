use sqlx::postgres::PgConnectOptions;
use sqlx::{ConnectOptions, Connection, Executor, PgConnection};

use crate::Result;

const PASSWORD_CONTEXT: &str = "a.cloud 2026-12-23 database password of the server";
const ROLE_NAME_LENGTH: usize = 20;
const LOCK: i32 = 0x6163_736c;
const GRANTS: &str = include_str!("../sql/server_login/grants.sql");
const CLOSE_TO_PUBLIC: &str = include_str!("../sql/server_login/close_to_public.sql");
const QUIET: &str = include_str!("../sql/server_login/keep_password_out_of_logs.sql");

#[derive(Clone)]
pub struct ServerLogin {
    owner: PgConnectOptions,
    role: String,
    password: String,
}

pub(crate) fn role_of(database: &str) -> String {
    let name = blake3::hash(database.as_bytes()).to_hex();
    format!("acl_s_{}", &name[..ROLE_NAME_LENGTH])
}

impl ServerLogin {
    pub fn derive(database_url: &str, app_key: &str) -> Result<Self> {
        let owner: PgConnectOptions = database_url.parse()?;
        let database = owner
            .get_database()
            .unwrap_or_else(|| owner.get_username())
            .to_owned();
        let mut password = blake3::Hasher::new_derive_key(PASSWORD_CONTEXT);
        password
            .update(app_key.as_bytes())
            .update(&[0])
            .update(database.as_bytes());
        Ok(Self {
            owner,
            role: role_of(&database),
            password: password.finalize().to_hex().to_string(),
        })
    }

    pub fn role(&self) -> &str {
        &self.role
    }

    pub fn url(&self) -> String {
        self.options().to_url_lossy().to_string()
    }

    pub(crate) fn options(&self) -> PgConnectOptions {
        self.owner
            .clone()
            .username(&self.role)
            .password(&self.password)
    }

    pub(crate) async fn admit(&self, owner: &mut PgConnection) -> Result<bool> {
        let may_create_roles: bool = sqlx::query_scalar(
            "SELECT rolsuper OR rolcreaterole FROM pg_roles WHERE rolname = current_user",
        )
        .fetch_one(&mut *owner)
        .await?;
        if !may_create_roles {
            return Ok(false);
        }
        let mut tx = owner.begin().await?;
        sqlx::query("SELECT pg_advisory_xact_lock($1, 0)")
            .bind(LOCK)
            .execute(&mut *tx)
            .await?;
        sqlx::query(QUIET).execute(&mut *tx).await?;
        let exists: bool =
            sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM pg_roles WHERE rolname = $1)")
                .bind(&self.role)
                .fetch_one(&mut *tx)
                .await?;
        let verb = if exists { "ALTER" } else { "CREATE" };
        let statement = format!(
            "{verb} ROLE \"{}\" LOGIN PASSWORD '{}' NOSUPERUSER NOCREATEDB NOCREATEROLE NOINHERIT",
            self.role, self.password
        );
        tx.execute(statement.as_str()).await?;
        let closed: Vec<String> = sqlx::query_scalar(CLOSE_TO_PUBLIC)
            .fetch_all(&mut *tx)
            .await?;
        let grants: Vec<String> = sqlx::query_scalar(GRANTS)
            .bind(&self.role)
            .fetch_all(&mut *tx)
            .await?;
        for statement in closed.iter().chain(&grants) {
            tx.execute(statement.as_str()).await?;
        }
        tx.commit().await?;
        Ok(true)
    }
}
