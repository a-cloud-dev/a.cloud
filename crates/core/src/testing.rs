pub mod clock;
pub mod filing;
pub mod haste;
pub mod history;
pub mod leaving;
pub mod library;
pub mod locks;
pub mod notices;
pub mod pending_rights;
pub mod plans;
pub mod plugin_fill;
pub mod plugin_secrets;
pub mod plugin_sql;
pub mod plugin_store;
pub mod plugin_work;
pub mod rights;
pub mod settings;
pub mod sharing;
pub mod stalling;
pub mod statements;
pub mod teams;

use sqlx::{Connection, PgConnection, PgPool};

pub mod aging;
pub mod assets;
pub mod chain;
pub mod counted;
pub mod groups;
pub mod holds;
pub mod hooks;
pub mod invitations;
pub mod releases;
pub mod rewrites;
pub mod uploads;

use crate::iam::{By, Client, Iam, Targets};
use crate::secret::{random_token, unix_now};
use crate::server_login::role_of;
use crate::{Cloud, Result};
use acloud_base::rights::Proof;
use acloud_base::{Db, Error, Tx};

const PREFIX: &str = "acloud_t_";
const IDLE_AFTER_SECONDS: i64 = 900;

impl Cloud {
    #[must_use]
    pub fn by(&self, person: i64) -> By<'_> {
        let client = Client {
            address: String::new(),
            agent: String::new(),
        };
        By::Person(acloud_base::Ctx::person(person, &self.iam), client)
    }
}

pub struct TestDatabase {
    pub url: String,
    admin_url: String,
    name: String,
}

pub fn gate_over(db: &PgPool) -> Iam {
    Iam::new(
        Db::new(db.clone()),
        Proof::default(),
        std::sync::Arc::new(Targets),
    )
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
                    remove(&mut admin, &name).await;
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

async fn remove(admin: &mut PgConnection, name: &str) {
    for statement in [
        format!("DROP DATABASE IF EXISTS \"{name}\" WITH (FORCE)"),
        format!("DROP ROLE IF EXISTS \"{}\"", role_of(name)),
    ] {
        if let Err(error) = sqlx::query(&statement).execute(&mut *admin).await {
            tracing::warn!(%error, "a test database was not removed");
        }
    }
}

fn created_at(name: &str) -> Option<i64> {
    let (stamp, _) = name.strip_prefix(PREFIX)?.split_once('_')?;
    stamp.parse().ok()
}

const fn is_left_over((created, sessions): (i64, i64), now: i64) -> bool {
    sessions == 0 && created + IDLE_AFTER_SECONDS < now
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
        let Some(created) = created_at(&name) else {
            continue;
        };
        if is_left_over((created, sessions), now) {
            remove(admin, &name).await;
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

pub async fn cut_listeners(url: &str) -> Result<u64> {
    let mut connection = PgConnection::connect(url).await?;
    let cut = sqlx::query(
        "SELECT pg_terminate_backend(pid) FROM pg_stat_activity
         WHERE datname = current_database() AND query LIKE 'LISTEN%'",
    )
    .execute(&mut connection)
    .await?;
    Ok(cut.rows_affected())
}

pub async fn many_files(db: &sqlx::PgPool, owner: i64, count: i32) -> Result<()> {
    sqlx::query(
        "INSERT INTO nodes (owner_id, parent_id, name, is_dir, size, mime, blob, etag, mtime, created_at)
         SELECT $1, id, 'a rather long name of a file, number ' || number, FALSE, 1, 'text/plain',
                repeat('a', 64), fresh_etag(), 1, 1
         FROM nodes, generate_series(1, $2) AS number WHERE owner_id = $1 AND parent_id IS NULL",
    )
    .bind(owner)
    .bind(count)
    .execute(db)
    .await?;
    Ok(())
}

pub async fn many_files_at(url: &str, owner: i64, count: i32) -> Result<()> {
    let db = acloud_base::pool::options().connect(url).await?;
    many_files(&db, owner, count).await
}

pub async fn set_email(db: &sqlx::PgPool, user_id: i64, address: &str) -> Result<()> {
    sqlx::query("UPDATE users SET email = $2, email_confirmed = TRUE WHERE id = $1")
        .bind(user_id)
        .bind(address)
        .execute(db)
        .await?;
    Ok(())
}

pub async fn waiting_in_a_transaction(url: &str) -> Result<i64> {
    let mut connection = PgConnection::connect(url).await?;
    let count = sqlx::query_scalar(
        "SELECT count(*) FROM pg_stat_activity
         WHERE datname = current_database() AND state LIKE 'idle in transaction%'",
    )
    .fetch_one(&mut connection)
    .await?;
    connection.close().await?;
    Ok(count)
}

pub async fn hold_table(url: &str, table: &'static str) -> Result<PgConnection> {
    let mut connection = PgConnection::connect(url).await?;
    sqlx::query("BEGIN").execute(&mut connection).await?;
    sqlx::query(&format!("LOCK TABLE {table} IN ACCESS EXCLUSIVE MODE"))
        .execute(&mut connection)
        .await?;
    Ok(connection)
}

pub async fn committed<T, E: From<Error>>(
    cloud: &Cloud,
    work: impl AsyncFnOnce(&mut Tx) -> std::result::Result<T, E>,
) -> std::result::Result<T, E> {
    let mut tx = cloud.base.begin();
    let done = work(&mut tx).await?;
    tx.commit().await?;
    Ok(done)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_test_that_slept_with_its_computer_keeps_its_database() {
        let a_day_later = 86_400;
        assert!(!is_left_over((0, 1), a_day_later));
        assert!(is_left_over((0, 0), a_day_later));
        assert!(!is_left_over((0, 0), IDLE_AFTER_SECONDS));
    }

    #[test]
    fn only_a_name_with_a_timestamp_has_an_age() {
        assert_eq!(created_at("acloud_t_1700000000_ab12"), Some(1_700_000_000));
        assert_eq!(created_at("acloud_t_wiki_ab12"), None);
        assert_eq!(created_at("acloud_t_1700000000"), None);
        assert_eq!(created_at("acloud"), None);
    }
}
