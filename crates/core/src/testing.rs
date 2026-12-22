pub mod plugin_fill;
pub mod plugin_sql;
pub mod plugin_store;
pub mod plugin_work;
pub mod rights;

use sqlx::{Connection, PgConnection};

use crate::Result;
use crate::secret::{random_token, unix_now};

const PREFIX: &str = "acloud_t_";
const STALE_AFTER_SECONDS: i64 = 3600;
const IDLE_AFTER_SECONDS: i64 = 120;

pub struct TestDatabase {
    pub url: String,
    admin_url: String,
    name: String,
}

impl Drop for TestDatabase {
    fn drop(&mut self) {
        let (admin_url, name) = (self.admin_url.clone(), self.name.clone());
        let work = std::thread::spawn(move || {
            let Ok(runtime) = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            else {
                return;
            };
            runtime.block_on(async {
                if let Ok(mut admin) = PgConnection::connect(&admin_url).await {
                    let _ =
                        sqlx::query(&format!("DROP DATABASE IF EXISTS \"{name}\" WITH (FORCE)"))
                            .execute(&mut admin)
                            .await;
                }
            });
        });
        let _ = work.join();
    }
}

impl TestDatabase {
    pub fn keep(self) -> String {
        let url = self.url.clone();
        std::mem::forget(self);

        url
    }
}

pub async fn create_database(base_url: &str) -> Result<TestDatabase> {
    let name = format!("{PREFIX}{}_{}", unix_now(), random_token(8).to_lowercase());
    let mut admin = PgConnection::connect(base_url).await?;
    drop_leftovers(&mut admin).await?;
    sqlx::query(&format!("CREATE DATABASE \"{name}\""))
        .execute(&mut admin)
        .await?;
    let url = match base_url.rsplit_once('/') {
        Some((server, _)) => format!("{server}/{name}"),
        None => base_url.to_owned(),
    };

    Ok(TestDatabase {
        url,
        admin_url: base_url.to_owned(),
        name,
    })
}

pub async fn empty_database(base_url: &str) -> Result<String> {
    Ok(create_database(base_url).await?.keep())
}

async fn drop_leftovers(admin: &mut PgConnection) -> Result<()> {
    let rows: Vec<(String, i64)> = sqlx::query_as(
        "SELECT d.datname, (SELECT count(*) FROM pg_stat_activity a WHERE a.datname = d.datname) \
         FROM pg_database d WHERE d.datname LIKE 'acloud\\_t\\_%'",
    )
    .fetch_all(&mut *admin)
    .await?;
    let now = unix_now();
    for (name, sessions) in rows {
        let created: i64 = name
            .strip_prefix(PREFIX)
            .and_then(|rest| rest.split('_').next())
            .and_then(|stamp| stamp.parse().ok())
            .unwrap_or(0);
        let is_stale = created + STALE_AFTER_SECONDS < now;
        let is_idle = sessions == 0 && created + IDLE_AFTER_SECONDS < now;
        if is_stale || is_idle {
            let _ = sqlx::query(&format!("DROP DATABASE IF EXISTS \"{name}\" WITH (FORCE)"))
                .execute(&mut *admin)
                .await;
        }
    }

    Ok(())
}

pub async fn expire_all_locks(db: &sqlx::PgPool) -> Result<()> {
    sqlx::query("UPDATE node_locks SET expires_at = 1")
        .execute(db)
        .await?;

    Ok(())
}

pub async fn set_email(db: &sqlx::PgPool, user_id: i64, address: &str) -> Result<()> {
    sqlx::query("UPDATE users SET email = $2 WHERE id = $1")
        .bind(user_id)
        .bind(address)
        .execute(db)
        .await?;
    Ok(())
}
