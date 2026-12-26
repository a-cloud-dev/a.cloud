use sqlx::postgres::PgConnectOptions;
use sqlx::{Connection, Executor, PgConnection};

use super::names::StoreName;
use super::previous::leave_running_version_working;
use super::roles::{
    PLUGIN_LOCK, Store, grant_statements, keep_secrets_out_of_logs, lock_plugin, password, run,
};
use super::{SqlHost, errors, gate, verify};
use crate::capabilities::{CapabilityError, CapabilityResult};
use crate::secret::unix_now;

const MAX_MIGRATIONS: usize = 1000;
const MAX_REASON_CHARS: usize = 500;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Migration {
    pub number: i64,
    pub name: String,
    pub statements: String,
}

impl Migration {
    fn checksum(&self) -> String {
        blake3::hash(self.statements.as_bytes())
            .to_hex()
            .to_string()
    }
}

pub fn check_migrations(migrations: &[Migration]) -> CapabilityResult<()> {
    let is_ordered = migrations
        .windows(2)
        .all(|two| two[0].number < two[1].number);
    if migrations.len() > MAX_MIGRATIONS
        || !is_ordered
        || migrations.iter().any(|migration| migration.number < 1)
    {
        return Err(CapabilityError::Invalid(
            "migrations are numbered upwards from 1".into(),
        ));
    }
    for migration in migrations {
        gate::migration(&migration.statements)?;
    }
    Ok(())
}

fn refused(migration: &Migration, error: sqlx::Error) -> CapabilityError {
    let reason = error.as_database_error().map(|found| {
        found
            .message()
            .chars()
            .take(MAX_REASON_CHARS)
            .collect::<String>()
    });
    match reason {
        Some(reason) => {
            CapabilityError::Invalid(format!("migration {} failed: {reason}", migration.number))
        }
        None => errors::map(error),
    }
}

fn newest_of(migrations: &[Migration]) -> i64 {
    migrations.last().map_or(0, |migration| migration.number)
}

pub(super) async fn pending<'a>(
    connection: &mut PgConnection,
    plugin: &str,
    migrations: &'a [Migration],
) -> CapabilityResult<Vec<&'a Migration>> {
    let applied: Vec<(i64, String, i64)> = sqlx::query_as(
        "SELECT number, checksum, compatible_from FROM plugin_sql_migrations
         WHERE plugin_id = $1 ORDER BY number",
    )
    .bind(plugin)
    .fetch_all(connection)
    .await?;
    let (newest, floor) = applied
        .last()
        .map_or((0, 0), |(number, _, floor)| (*number, *floor));
    let known = newest_of(migrations);
    if known < newest && known < floor {
        return Err(CapabilityError::Conflict(format!(
            "the database is at migration {newest} and supports versions from migration {floor}, \
             this version ends at {known}"
        )));
    }
    let mut waiting = Vec::new();
    for migration in migrations {
        match applied
            .iter()
            .find(|(number, ..)| *number == migration.number)
        {
            Some((_, checksum, _)) if *checksum == migration.checksum() => {}
            None if migration.number > newest => waiting.push(migration),
            _ => {
                return Err(CapabilityError::Conflict(format!(
                    "migration {} differs from what was applied",
                    migration.number
                )));
            }
        }
    }
    Ok(waiting)
}

async fn set_login(
    admin: &sqlx::PgPool,
    role: &StoreName,
    secret: Option<&str>,
) -> Result<(), sqlx::Error> {
    let mut tx = admin.begin().await?;
    keep_secrets_out_of_logs(&mut tx).await?;
    let statement = match secret {
        Some(secret) => format!("ALTER ROLE \"{role}\" LOGIN PASSWORD '{secret}'"),
        None => format!("ALTER ROLE \"{role}\" NOLOGIN PASSWORD NULL"),
    };
    tx.execute(statement.as_str()).await?;
    tx.commit().await
}

async fn enter_schema(
    connection: &mut PgConnection,
    store: &Store,
    timeout_millis: u128,
) -> Result<(), sqlx::Error> {
    let schema = &store.schema_name;
    let owner = &store.owner_role;
    run(
        connection,
        &[
            format!("SET LOCAL ROLE \"{owner}\""),
            format!("SET LOCAL search_path = \"{schema}\""),
            format!("SET LOCAL statement_timeout = {timeout_millis}"),
            "SET LOCAL lock_timeout = '10s'".to_owned(),
            "SET LOCAL standard_conforming_strings = on".to_owned(),
        ],
    )
    .await
}

fn as_migrator(admin: &sqlx::PgPool, store: &Store, secret: &str) -> PgConnectOptions {
    PgConnectOptions::clone(&admin.connect_options())
        .username(store.migrator_role.as_str())
        .password(secret)
}

pub(super) async fn replay(
    admin: &sqlx::PgPool,
    store: &Store,
    migrations: &[Migration],
    timeout_millis: u128,
) -> CapabilityResult<()> {
    let secret = password();
    set_login(admin, &store.migrator_role, Some(&secret)).await?;
    let options = as_migrator(admin, store, &secret);
    let outcome = replay_as(&options, store, migrations, timeout_millis).await;
    set_login(admin, &store.migrator_role, None).await?;
    outcome
}

async fn replay_as(
    options: &PgConnectOptions,
    store: &Store,
    migrations: &[Migration],
    timeout_millis: u128,
) -> CapabilityResult<()> {
    let mut connection = PgConnection::connect_with(options).await?;
    let mut tx = connection.begin().await?;
    enter_schema(&mut tx, store, timeout_millis).await?;
    for migration in migrations {
        execute(&mut tx, migration).await?;
    }
    verify::seal_tables(&mut tx, store.schema_name.as_str()).await?;
    tx.commit().await?;
    connection.close().await?;
    Ok(())
}

async fn execute(connection: &mut PgConnection, migration: &Migration) -> CapabilityResult<()> {
    for statement in gate::migration(&migration.statements)? {
        sqlx::query(statement)
            .persistent(false)
            .execute(&mut *connection)
            .await
            .map_err(|error| refused(migration, error))?;
    }
    Ok(())
}

async fn apply(
    connection: &mut PgConnection,
    store: &Store,
    migration: &Migration,
    floor: i64,
) -> CapabilityResult<()> {
    execute(connection, migration).await?;
    connection.execute("RESET ROLE").await?;
    sqlx::query("SELECT acloud_plugin_host.record_migration($1, $2, $3, $4, $5, $6)")
        .bind(migration.number)
        .bind(&migration.name)
        .bind(&migration.statements)
        .bind(migration.checksum())
        .bind(floor)
        .bind(unix_now())
        .execute(&mut *connection)
        .await?;
    let owner = format!("SET LOCAL ROLE \"{}\"", store.owner_role);
    connection.execute(owner.as_str()).await?;
    Ok(())
}

struct Change<'a> {
    plugin: &'a str,
    waiting: &'a [&'a Migration],
    floor: i64,
}

impl SqlHost {
    pub async fn migrate(&self, plugin: &str, migrations: &[Migration]) -> CapabilityResult<()> {
        self.upgrade(plugin, migrations, None).await
    }

    pub async fn upgrade(
        &self,
        plugin: &str,
        migrations: &[Migration],
        compatible_from: Option<i64>,
    ) -> CapabilityResult<()> {
        check_migrations(migrations)?;
        let (host, plugin, migrations) = (self.clone(), plugin.to_owned(), migrations.to_vec());
        uninterrupted(async move {
            host.migrate_locked(&plugin, &migrations, compatible_from)
                .await
        })
        .await
    }

    async fn migrate_locked(
        &self,
        plugin: &str,
        migrations: &[Migration],
        compatible_from: Option<i64>,
    ) -> CapabilityResult<()> {
        let store = self.ensure_store(plugin).await?;
        let mut lock = self.inner.owner.acquire().await?.detach();
        sqlx::query("SELECT pg_advisory_lock($1, hashtext($2))")
            .bind(PLUGIN_LOCK + 1)
            .bind(plugin)
            .execute(&mut lock)
            .await?;
        let waiting = pending(&mut lock, plugin, migrations).await?;
        if waiting.is_empty() {
            return Ok(lock.close().await?);
        }
        leave_running_version_working(&mut lock, plugin, &waiting, compatible_from).await?;
        let secret = password();
        set_login(&self.inner.owner, &store.migrator_role, Some(&secret)).await?;
        let change = Change {
            plugin,
            waiting: &waiting,
            floor: compatible_from.unwrap_or_else(|| newest_of(migrations)),
        };
        let outcome = self.migrate_as(&store, &secret, &change).await;
        let closed = set_login(&self.inner.owner, &store.migrator_role, None).await;
        self.forget(plugin).await;
        lock.close().await?;
        outcome?;
        Ok(closed?)
    }

    async fn migrate_as(
        &self,
        store: &Store,
        secret: &str,
        change: &Change<'_>,
    ) -> CapabilityResult<()> {
        let plugin = change.plugin;
        let mut logins_held = self.inner.owner.begin().await?;
        lock_plugin(&mut logins_held, plugin).await?;
        let logins: Vec<StoreName> =
            sqlx::query_scalar("SELECT role_name FROM plugin_sql_logins WHERE plugin_id = $1")
                .bind(plugin)
                .fetch_all(&mut *logins_held)
                .await?;
        self.run_as_migrator(store, secret, change, &logins).await?;
        logins_held.commit().await?;
        Ok(())
    }

    async fn run_as_migrator(
        &self,
        store: &Store,
        secret: &str,
        change: &Change<'_>,
        logins: &[StoreName],
    ) -> CapabilityResult<()> {
        let (_bounded, options) = self.bounded(self.migrator(store, secret))?;
        let mut connection = PgConnection::connect_with(&options).await?;
        let mut tx = connection.begin().await?;
        let timeout = self.inner.limits.migration_timeout.as_millis();
        enter_schema(&mut tx, store, timeout).await?;
        verify::open_tables(&mut tx, store.schema_name.as_str()).await?;
        for migration in change.waiting {
            apply(&mut tx, store, migration, change.floor).await?;
        }
        verify::seal_tables(&mut tx, store.schema_name.as_str()).await?;
        for role in logins {
            run(&mut tx, &grant_statements(&store.schema_name, role)).await?;
        }
        tx.commit().await?;
        connection.close().await?;
        Ok(())
    }

    fn migrator(&self, store: &Store, secret: &str) -> PgConnectOptions {
        as_migrator(&self.inner.owner, store, secret)
    }

    pub async fn recover(&self) -> CapabilityResult<()> {
        let stores: Vec<(String, StoreName)> = sqlx::query_as(
            "SELECT s.plugin_id, s.migrator_role FROM plugin_sql_schemas s
             JOIN pg_roles r ON r.rolname = s.migrator_role WHERE r.rolcanlogin",
        )
        .fetch_all(&self.inner.owner)
        .await?;
        for (plugin, migrator) in stores {
            let mut lock = self.inner.owner.acquire().await?.detach();
            let is_idle: bool = sqlx::query_scalar("SELECT pg_try_advisory_lock($1, hashtext($2))")
                .bind(PLUGIN_LOCK + 1)
                .bind(&plugin)
                .fetch_one(&mut lock)
                .await?;
            if is_idle {
                set_login(&self.inner.owner, &migrator, None).await?;
            }
            lock.close().await?;
        }
        Ok(())
    }
}

async fn uninterrupted(
    work: impl Future<Output = CapabilityResult<()>> + Send + 'static,
) -> CapabilityResult<()> {
    tokio::spawn(work)
        .await
        .map_err(|_| CapabilityError::Unavailable)?
}
