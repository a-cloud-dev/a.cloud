use std::sync::Arc;

use acloud_store::{Limits, SecretVault, Stores, VaultError};
use sqlx::{PgConnection, PgExecutor};

use crate::{Cloud, Result};

pub struct PlainVault;

impl SecretVault for PlainVault {
    fn seal(&self, plain: &str) -> std::result::Result<String, VaultError> {
        Ok(plain.to_owned())
    }

    fn open(&self, sealed: &str) -> std::result::Result<String, VaultError> {
        Ok(sealed.to_owned())
    }
}

pub fn stores(cloud: &Cloud) -> Stores {
    Stores::new(
        cloud.db.clone(),
        cloud.owner.clone(),
        Arc::new(PlainVault),
        Limits::default(),
    )
}

pub async fn plugin_roles<'e>(db: impl PgExecutor<'e>) -> Result<Vec<String>> {
    let roles = sqlx::query_scalar(
        "SELECT role_name FROM plugin_sql_logins
         UNION ALL SELECT migrator_role FROM plugin_sql_schemas
         UNION ALL SELECT owner_role FROM plugin_sql_schemas",
    )
    .fetch_all(db)
    .await?;
    Ok(roles)
}

pub async fn drop_roles(admin: &mut PgConnection, roles: &[String]) {
    for role in roles {
        let statement = format!("DROP ROLE IF EXISTS \"{role}\"");
        if let Err(error) = sqlx::query(&statement).execute(&mut *admin).await {
            tracing::warn!(%error, "a test role was not dropped");
        }
    }
}

pub async fn plugin_role_count<'e>(db: impl PgExecutor<'e>) -> Result<i64> {
    let count = sqlx::query_scalar(
        "SELECT count(*) FROM pg_roles WHERE rolname IN (
         SELECT owner_role FROM plugin_sql_schemas UNION SELECT role_name FROM plugin_sql_logins)",
    )
    .fetch_one(db)
    .await?;
    Ok(count)
}

pub async fn login<'e>(
    db: impl PgExecutor<'e>,
    plugin: &str,
    tenant: &str,
) -> Result<(String, String)> {
    let login = sqlx::query_as(
        "SELECT role_name, sealed_password FROM plugin_sql_logins
         WHERE plugin_id = $1 AND tenant = $2",
    )
    .bind(plugin)
    .bind(tenant)
    .fetch_one(db)
    .await?;
    Ok(login)
}

pub async fn schema_name<'e>(db: impl PgExecutor<'e>, plugin: &str) -> Result<String> {
    let name =
        sqlx::query_scalar("SELECT schema_name FROM plugin_sql_schemas WHERE plugin_id = $1")
            .bind(plugin)
            .fetch_one(db)
            .await?;
    Ok(name)
}

pub async fn rename_schema<'e>(db: impl PgExecutor<'e>, plugin: &str, name: &str) -> Result<()> {
    sqlx::query("UPDATE plugin_sql_schemas SET schema_name = $2 WHERE plugin_id = $1")
        .bind(plugin)
        .bind(name)
        .execute(db)
        .await?;
    Ok(())
}

pub async fn give_store_to<'e>(
    db: impl PgExecutor<'e>,
    plugin: &str,
    authority: &str,
) -> Result<()> {
    sqlx::query("UPDATE plugin_sql_schemas SET authority = $2 WHERE plugin_id = $1")
        .bind(plugin)
        .bind(authority)
        .execute(db)
        .await?;
    Ok(())
}

pub async fn owner_role<'e>(db: impl PgExecutor<'e>, plugin: &str) -> Result<String> {
    let role = sqlx::query_scalar("SELECT owner_role FROM plugin_sql_schemas WHERE plugin_id = $1")
        .bind(plugin)
        .fetch_one(db)
        .await?;
    Ok(role)
}

pub async fn migrator_role<'e>(db: impl PgExecutor<'e>, plugin: &str) -> Result<String> {
    let role =
        sqlx::query_scalar("SELECT migrator_role FROM plugin_sql_schemas WHERE plugin_id = $1")
            .bind(plugin)
            .fetch_one(db)
            .await?;
    Ok(role)
}

pub async fn applied_migrations<'e>(db: impl PgExecutor<'e>) -> Result<i64> {
    let count = sqlx::query_scalar("SELECT count(*) FROM plugin_sql_migrations")
        .fetch_one(db)
        .await?;
    Ok(count)
}

pub async fn migrator_can_log_in<'e>(db: impl PgExecutor<'e>, plugin: &str) -> Result<bool> {
    let can = sqlx::query_scalar(
        "SELECT rolcanlogin FROM pg_roles
         WHERE rolname = (SELECT migrator_role FROM plugin_sql_schemas WHERE plugin_id = $1)",
    )
    .bind(plugin)
    .fetch_one(db)
    .await?;
    Ok(can)
}

pub async fn can_log_in<'e>(db: impl PgExecutor<'e>, role: &str) -> Result<bool> {
    let can = sqlx::query_scalar("SELECT rolcanlogin FROM pg_roles WHERE rolname = $1")
        .bind(role)
        .fetch_one(db)
        .await?;
    Ok(can)
}

pub async fn allow_login<'e>(db: impl PgExecutor<'e>, role: &str) -> Result<()> {
    sqlx::query(&format!("ALTER ROLE \"{role}\" LOGIN"))
        .execute(db)
        .await?;
    Ok(())
}

pub async fn busy_plugin_connections<'e>(db: impl PgExecutor<'e>) -> Result<i64> {
    let busy = sqlx::query_scalar(
        "SELECT count(*) FROM pg_stat_activity
         WHERE datname = current_database() AND usename LIKE 'acl\\_l\\_%' AND state <> 'idle'",
    )
    .fetch_one(db)
    .await?;
    Ok(busy)
}

pub async fn visible_notes<'e>(db: impl PgExecutor<'e>) -> Result<i64> {
    let count = sqlx::query_scalar("SELECT count(*) FROM notes")
        .fetch_one(db)
        .await?;
    Ok(count)
}

pub async fn visible_titles<'e>(db: impl PgExecutor<'e>) -> Result<String> {
    let titles = sqlx::query_scalar("SELECT coalesce(string_agg(title, ','), '') FROM notes")
        .fetch_one(db)
        .await?;
    Ok(titles)
}

pub async fn fill_shares<'e>(
    db: impl PgExecutor<'e>,
    plugin: &str,
    resource: (&str, &str),
    count: i32,
) -> Result<()> {
    sqlx::query(
        "WITH made AS (
             INSERT INTO groups (name)
             SELECT 'filler-' || n FROM generate_series(1, $4) AS n RETURNING id)
         INSERT INTO plugin_resource_shares
         (tenant, plugin_id, kind, resource_id, group_id, actions, created_at)
         SELECT 'main', $1, $2, $3, id, ARRAY['read'], 0 FROM made",
    )
    .bind(plugin)
    .bind(resource.0)
    .bind(resource.1)
    .bind(count)
    .execute(db)
    .await?;
    Ok(())
}

pub async fn old_share<'e>(
    db: impl PgExecutor<'e>,
    plugin: &str,
    resource: (&str, &str),
    user: Option<i64>,
    actions: &[&str],
) -> Result<()> {
    sqlx::query(
        "INSERT INTO plugin_resource_shares
         (tenant, plugin_id, kind, resource_id, user_id, everyone, actions, created_at)
         SELECT tenant, plugin_id, kind, resource_id, $4, $4 IS NULL, $5, 0
         FROM plugin_resources WHERE (plugin_id, kind, resource_id) = ($1, $2, $3)
         ON CONFLICT (tenant, plugin_id, kind, resource_id, user_id, group_id)
         DO UPDATE SET actions = excluded.actions",
    )
    .bind(plugin)
    .bind(resource.0)
    .bind(resource.1)
    .bind(user)
    .bind(actions)
    .execute(db)
    .await?;
    Ok(())
}

pub async fn resource_number<'e>(
    db: impl PgExecutor<'e>,
    tenant: &str,
    plugin: &str,
    id: &str,
) -> Result<i64> {
    let number = sqlx::query_scalar(
        "SELECT number FROM plugin_resources
         WHERE tenant = $1 AND plugin_id = $2 AND resource_id = $3",
    )
    .bind(tenant)
    .bind(plugin)
    .bind(id)
    .fetch_one(db)
    .await?;
    Ok(number)
}

pub async fn secret_rows<'e>(db: impl PgExecutor<'e>) -> Result<Vec<(String, String)>> {
    Ok(
        sqlx::query_as("SELECT sealed, host FROM plugin_secrets ORDER BY name")
            .fetch_all(db)
            .await?,
    )
}

pub async fn audit_text<'e>(db: impl PgExecutor<'e>) -> Result<String> {
    Ok(sqlx::query_scalar(
        "SELECT coalesce(string_agg(row_to_json(a)::text, ' '), '') FROM audit_events a",
    )
    .fetch_one(db)
    .await?)
}

pub async fn hide_secrets<'e>(db: impl PgExecutor<'e>) -> Result<()> {
    sqlx::query("ALTER TABLE plugin_secrets RENAME TO plugin_secrets_hidden")
        .execute(db)
        .await?;
    Ok(())
}

pub async fn break_file_walks(db: &mut PgConnection, root: i64) -> Result<()> {
    sqlx::query(
        "CREATE FUNCTION refuse_file_walk() RETURNS trigger LANGUAGE plpgsql AS
         $$ BEGIN RAISE EXCEPTION 'this folder cannot be read'; END $$",
    )
    .execute(&mut *db)
    .await?;
    let trigger = format!(
        "CREATE TRIGGER refuse_file_walk BEFORE INSERT ON plugin_file_seen FOR EACH ROW
         WHEN (NEW.root_id = {root} AND NEW.node_id <> NEW.root_id)
         EXECUTE FUNCTION refuse_file_walk()"
    );
    sqlx::query(&trigger).execute(&mut *db).await?;
    Ok(())
}

pub async fn mend_file_walks(db: &mut PgConnection) -> Result<()> {
    sqlx::query("DROP TRIGGER refuse_file_walk ON plugin_file_seen")
        .execute(db)
        .await?;
    Ok(())
}

pub async fn kept_key<'e>(db: impl PgExecutor<'e>, plugin: &str, name: &str) -> Result<String> {
    Ok(
        sqlx::query_scalar("SELECT sealed FROM plugin_keys WHERE plugin_id = $1 AND name = $2")
            .bind(plugin)
            .bind(name)
            .fetch_one(db)
            .await?,
    )
}

pub async fn copy_key<'e>(db: impl PgExecutor<'e>, from: &str, to: &str) -> Result<()> {
    sqlx::query(
        "INSERT INTO plugin_keys (tenant, plugin_id, name, sealed, public, created_at)
         SELECT tenant, plugin_id, $2, sealed, public, created_at
         FROM plugin_keys WHERE name = $1",
    )
    .bind(from)
    .bind(to)
    .execute(db)
    .await?;
    Ok(())
}

pub async fn garble_manifest<'e>(
    db: impl PgExecutor<'e>,
    plugin: &str,
    version: &str,
) -> Result<()> {
    sqlx::query(
        "UPDATE plugin_component_artifacts
         SET manifest_json = jsonb_set(manifest_json, '{capabilities}', '\"everything\"')
         WHERE plugin_id = $1 AND version = $2",
    )
    .bind(plugin)
    .bind(version)
    .execute(db)
    .await?;
    Ok(())
}

pub async fn put_key<'e>(db: impl PgExecutor<'e>, plugin: &str, name: &str) -> Result<()> {
    sqlx::query(
        "INSERT INTO plugin_keys (tenant, plugin_id, name, sealed, public, created_at)
         VALUES ('default', $1, $2, 'sealed', 'PUBLICHALF', 1700000000000000)",
    )
    .bind(plugin)
    .bind(name)
    .execute(db)
    .await?;
    Ok(())
}

pub async fn redeclare_default(db: &sqlx::PgPool, name: &str, default: &str) -> Result<()> {
    sqlx::query(
        "UPDATE plugin_component_artifacts SET manifest_json =
         jsonb_set(manifest_json, ARRAY['config', 'instance', $1, 'default'], to_jsonb($2::text))",
    )
    .bind(name)
    .bind(default)
    .execute(db)
    .await?;
    Ok(())
}

pub async fn install_app<'e>(db: impl PgExecutor<'e>, id: &str) -> Result<()> {
    sqlx::query(
        "INSERT INTO plugins (id, version, runtime, manifest_json, enabled, status,
         installed_at, updated_at) VALUES ($1, '1', 'component', '{}', true, 'active', 0, 0)",
    )
    .bind(id)
    .execute(db)
    .await?;
    Ok(())
}

pub async fn state_of_apps<'e>(db: impl PgExecutor<'e>) -> Result<String> {
    Ok(sqlx::query_scalar(
        "SELECT concat_ws('/',
             (SELECT string_agg(id || enabled, ',' ORDER BY id) FROM plugins),
             (SELECT string_agg(scope || revision, ',' ORDER BY scope) FROM plugin_component_scopes),
             (SELECT count(*) FROM plugin_component_grants),
             (SELECT count(*) FROM plugin_component_approvals),
             (SELECT count(*) FROM plugin_component_authorities))",
    )
    .fetch_one(db)
    .await?)
}

pub async fn entries<'e>(db: impl PgExecutor<'e>, plugin: &str) -> Result<Vec<String>> {
    let entries = sqlx::query_scalar(
        "SELECT entry_id FROM plugin_search_entries WHERE plugin_id = $1 ORDER BY entry_id",
    )
    .bind(plugin)
    .fetch_all(db)
    .await?;
    Ok(entries)
}

pub async fn forget_who_left<'e>(db: impl PgExecutor<'e>) -> Result<()> {
    sqlx::query("DELETE FROM plugin_resources_left")
        .execute(db)
        .await?;
    Ok(())
}
