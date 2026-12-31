use sqlx::{Executor, PgConnection, Postgres, Transaction};

use crate::names::{LOGIN, MIGRATOR, OWNER, SCHEMA, StoreName};
use crate::{Error, Result};
use crate::{Stores, error};
use acloud_base::secret::{random_token, unix_now};

pub(crate) const PLUGIN_LOCK: i32 = 0x6163_7371;
const SHARED_RIGHTS_LOCK: i32 = PLUGIN_LOCK + 2;
const NODES: u32 = 8;
const PASSWORD_LENGTH: usize = 40;

#[derive(Debug, Clone, sqlx::FromRow)]
pub(crate) struct Store {
    pub(crate) authority: String,
    pub(crate) schema_name: StoreName,
    pub(crate) owner_role: StoreName,
    pub(crate) migrator_role: StoreName,
}

pub(crate) fn password() -> String {
    random_token(PASSWORD_LENGTH)
}

pub(crate) async fn run(
    connection: &mut PgConnection,
    statements: &[String],
) -> Result<(), sqlx::Error> {
    for statement in statements {
        connection.execute(statement.as_str()).await?;
    }
    Ok(())
}

pub(crate) async fn keep_secrets_out_of_logs(
    connection: &mut PgConnection,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "SELECT set_config('log_statement', 'none', true),
                set_config('log_min_error_statement', 'panic', true)
         WHERE current_setting('is_superuser') = 'on'",
    )
    .execute(connection)
    .await?;
    Ok(())
}

pub(crate) fn owner_statements(store: &Store) -> Vec<String> {
    let Store {
        schema_name: schema,
        owner_role: owner,
        migrator_role: migrator,
        ..
    } = store;
    vec![
        format!("CREATE ROLE \"{owner}\" NOLOGIN NOSUPERUSER NOCREATEDB NOCREATEROLE"),
        format!("CREATE ROLE \"{migrator}\" NOLOGIN NOSUPERUSER NOCREATEDB NOCREATEROLE NOINHERIT"),
        format!("GRANT \"{owner}\" TO \"{migrator}\" WITH INHERIT FALSE, SET TRUE"),
        format!("CREATE SCHEMA \"{schema}\" AUTHORIZATION \"{owner}\""),
        format!("REVOKE ALL ON SCHEMA \"{schema}\" FROM PUBLIC"),
        format!("GRANT USAGE ON SCHEMA acloud_plugin_host TO \"{owner}\", \"{migrator}\""),
        format!("GRANT EXECUTE ON FUNCTION acloud_plugin_host.tenant() TO \"{owner}\""),
        format!(
            "GRANT EXECUTE ON FUNCTION acloud_plugin_host.record_migration(bigint, text, text, \
             text, bigint, bigint) TO \"{migrator}\""
        ),
    ]
}

pub(crate) fn grant_statements(schema: &StoreName, role: &StoreName) -> Vec<String> {
    vec![
        format!(
            "GRANT SELECT, INSERT, UPDATE, DELETE ON ALL TABLES IN SCHEMA \"{schema}\" TO \"{role}\""
        ),
        format!("GRANT USAGE, SELECT ON ALL SEQUENCES IN SCHEMA \"{schema}\" TO \"{role}\""),
    ]
}

const RESTRICTED: &str = "SELECT
    has_database_privilege($1, current_database(), 'CREATE')
    OR has_database_privilege($1, current_database(), 'TEMP')
    OR has_schema_privilege($1, $2, 'CREATE')
    OR EXISTS (
        SELECT 1 FROM pg_namespace n
        WHERE n.nspname NOT LIKE 'pg\\_%'
          AND n.nspname NOT IN ('information_schema', $2, 'acloud_plugin_host')
          AND (has_schema_privilege($1, n.oid, 'USAGE')
               OR has_schema_privilege($1, n.oid, 'CREATE')))
    OR has_function_privilege($1, 'pg_catalog.lo_create(oid)', 'EXECUTE')
    OR has_function_privilege($1, 'pg_catalog.lo_from_bytea(oid,bytea)', 'EXECUTE')
    OR has_function_privilege($1, 'pg_catalog.pg_advisory_lock(bigint)', 'EXECUTE')
    OR EXISTS (
        SELECT 1 FROM pg_auth_members m JOIN pg_roles r ON r.oid = m.member
        WHERE r.rolname = $1)";

pub async fn lock_app(connection: &mut PgConnection, app: &str) -> Result<()> {
    sqlx::query("SELECT pg_advisory_xact_lock($1, hashtext($2))")
        .bind(PLUGIN_LOCK)
        .bind(app)
        .execute(connection)
        .await?;
    Ok(())
}

pub(crate) async fn lock_shared_rights(connection: &mut PgConnection) -> Result<(), sqlx::Error> {
    sqlx::query("SELECT pg_advisory_xact_lock($1, 0)")
        .bind(SHARED_RIGHTS_LOCK)
        .execute(connection)
        .await?;
    Ok(())
}

pub(crate) async fn find_store(
    connection: &mut PgConnection,
    plugin: &str,
) -> Result<Option<Store>, sqlx::Error> {
    sqlx::query_as(
        "SELECT authority, schema_name, owner_role, migrator_role
         FROM plugin_sql_schemas WHERE plugin_id = $1",
    )
    .bind(plugin)
    .fetch_optional(connection)
    .await
}

impl Stores {
    pub(crate) async fn ensure_store(&self, plugin: &str) -> Result<Store> {
        let mut tx = self.inner.owner.begin().await?;
        lock_app(&mut tx, plugin).await?;
        let authority: Option<String> = sqlx::query_scalar(
            "SELECT authority FROM plugin_component_publishers WHERE plugin_id = $1",
        )
        .bind(plugin)
        .fetch_optional(&mut *tx)
        .await?;
        let authority = authority.ok_or(Error::Denied)?;
        if let Some(store) = find_store(&mut tx, plugin).await? {
            return if store.authority == authority {
                Ok(store)
            } else {
                Err(Error::Denied)
            };
        }
        let store = Store {
            authority,
            schema_name: StoreName::fresh(SCHEMA),
            owner_role: StoreName::fresh(OWNER),
            migrator_role: StoreName::fresh(MIGRATOR),
        };
        lock_shared_rights(&mut tx).await?;
        run(&mut tx, &owner_statements(&store)).await?;
        insert_store(&mut tx, plugin, &store).await?;
        tx.commit().await?;
        Ok(store)
    }

    pub(crate) async fn ensure_login(
        &self,
        plugin: &str,
        tenant: &str,
    ) -> Result<(StoreName, String)> {
        let mut tx = self.inner.owner.begin().await?;
        lock_app(&mut tx, plugin).await?;
        let store = find_store(&mut tx, plugin)
            .await?
            .ok_or_else(|| Error::Invalid("the plugin has no store".into()))?;
        let found: Option<(StoreName, String)> = sqlx::query_as(
            "SELECT role_name, sealed_password FROM plugin_sql_logins
             WHERE plugin_id = $1 AND tenant = $2",
        )
        .bind(plugin)
        .bind(tenant)
        .fetch_optional(&mut *tx)
        .await?;
        if let Some((role, sealed)) = found {
            let password = self.inner.vault.open(&sealed).map_err(|error| {
                tracing::error!(%error, plugin, "a plugin database password cannot be read");
                Error::Unavailable
            })?;
            return Ok((role, password));
        }
        let login = self.create_login(&mut tx, &store, plugin, tenant).await?;
        tx.commit().await?;
        Ok(login)
    }

    async fn create_login(
        &self,
        tx: &mut Transaction<'_, Postgres>,
        store: &Store,
        plugin: &str,
        tenant: &str,
    ) -> Result<(StoreName, String)> {
        let (role, password) = (StoreName::fresh(LOGIN), password());
        let sealed = self
            .inner
            .vault
            .seal(&password)
            .map_err(|_| Error::Unavailable)?;
        let limits = &self.inner.limits;
        let schema = &store.schema_name;
        keep_secrets_out_of_logs(tx).await?;
        let mut statements = vec![format!(
            "CREATE ROLE \"{role}\" LOGIN PASSWORD '{password}' CONNECTION LIMIT {} NOSUPERUSER \
             NOCREATEDB NOCREATEROLE NOREPLICATION NOBYPASSRLS NOINHERIT",
            limits.connections_per_login.saturating_mul(NODES)
        )];
        statements.push(format!("GRANT USAGE ON SCHEMA \"{schema}\" TO \"{role}\""));
        statements.extend(grant_statements(schema, &role));
        statements.push(format!(
            "GRANT USAGE ON SCHEMA acloud_plugin_host TO \"{role}\""
        ));
        statements.push(format!(
            "GRANT EXECUTE ON FUNCTION acloud_plugin_host.tenant() TO \"{role}\""
        ));
        statements.push(format!(
            "GRANT EXECUTE ON FUNCTION acloud_plugin_host.emit(text, jsonb) TO \"{role}\""
        ));
        statements.push(format!(
            "GRANT EXECUTE ON FUNCTION acloud_plugin_host.apply(text) TO \"{role}\""
        ));
        lock_shared_rights(tx).await?;
        run(tx, &statements).await?;
        limit_temporary_files(tx, &role, limits.temp_file_kib).await?;
        require_restricted(tx, &role, schema).await?;
        sqlx::query(
            "INSERT INTO plugin_sql_logins
             (plugin_id, tenant, role_name, sealed_password, created_at)
             VALUES ($1, $2, $3, $4, $5)",
        )
        .bind(plugin)
        .bind(tenant)
        .bind(role.as_str())
        .bind(sealed)
        .bind(unix_now())
        .execute(&mut **tx)
        .await
        .map_err(error::map)?;
        Ok((role, password))
    }
}

async fn insert_store(
    connection: &mut PgConnection,
    plugin: &str,
    store: &Store,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO plugin_sql_schemas
         (plugin_id, authority, schema_name, owner_role, migrator_role, created_at)
         VALUES ($1, $2, $3, $4, $5, $6)",
    )
    .bind(plugin)
    .bind(&store.authority)
    .bind(store.schema_name.as_str())
    .bind(store.owner_role.as_str())
    .bind(store.migrator_role.as_str())
    .bind(unix_now())
    .execute(connection)
    .await?;
    Ok(())
}

async fn limit_temporary_files(
    connection: &mut PgConnection,
    role: &StoreName,
    kib: u32,
) -> Result<(), sqlx::Error> {
    let is_superuser: bool = sqlx::query_scalar("SELECT current_setting('is_superuser') = 'on'")
        .fetch_one(&mut *connection)
        .await?;
    if is_superuser {
        let statement = format!("ALTER ROLE \"{role}\" SET temp_file_limit = {kib}");
        connection.execute(statement.as_str()).await?;
    } else {
        tracing::warn!("temporary files of plugins are not limited without a database superuser");
    }
    Ok(())
}

async fn require_restricted(
    connection: &mut PgConnection,
    role: &StoreName,
    schema: &StoreName,
) -> Result<()> {
    let is_too_wide: bool = sqlx::query_scalar(RESTRICTED)
        .bind(role.as_str())
        .bind(schema.as_str())
        .fetch_one(connection)
        .await?;
    if is_too_wide {
        tracing::error!(
            "a plugin database role would hold rights outside its schema; \
             apply migration 1022 as a database superuser"
        );
        return Err(Error::Unavailable);
    }
    Ok(())
}
