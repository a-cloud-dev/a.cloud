use sqlx::PgPool;

use acloud_base::{Result, notices};
use acloud_rights::resources;

use crate::purge;

const OUTLIVES_REMOVAL: &str = "WITH RECURSIVE gone(table_id) AS (
        SELECT c.oid FROM pg_class c
        WHERE c.relnamespace = 'public'::regnamespace AND c.relname = ANY($1)
      UNION
        SELECT k.conrelid FROM pg_constraint k JOIN gone g ON k.confrelid = g.table_id
        WHERE k.contype = 'f' AND k.confdeltype = 'c')
    SELECT DISTINCT c.relname::text
    FROM pg_class c
    JOIN pg_attribute a ON a.attrelid = c.oid AND NOT a.attisdropped
    WHERE c.relnamespace = 'public'::regnamespace AND c.relkind IN ('r', 'p')
      AND a.attname IN ('plugin_id', 'app', 'consumer', 'provider')
      AND c.oid NOT IN (SELECT table_id FROM gone)
    ORDER BY 1";
const GONE_OTHERWISE: [&str; 4] = [
    "plugins",
    "plugin_sql_schemas",
    "plugin_component_generations",
    "plugin_component_members",
];
const NOT_THE_APPS: [&str; 6] = [
    "app_installations",
    "plugin_artwork",
    "plugin_author_replacements",
    "plugin_management_ended",
    "plugin_stops",
    "plugin_withdrawals",
];

const TAKEN_WHILE_ABSENT: [&str; 3] = [
    "assistant_confirmations",
    "notification_preferences",
    "plugin_data_owners",
];
const UNGUARDED: &str = "SELECT name FROM unnest($1::text[]) AS name
    WHERE NOT EXISTS (SELECT 1 FROM pg_trigger t
        WHERE t.tgrelid = name::regclass AND t.tgname = 'only_installed_apps_write')
    ORDER BY 1";

pub async fn tables_that_take_rows_of_absent_apps(db: &PgPool) -> Result<Vec<String>> {
    let guarded: Vec<&str> = deleted_from()
        .filter(|table| !TAKEN_WHILE_ABSENT.contains(table))
        .collect();
    Ok(sqlx::query_scalar(UNGUARDED)
        .bind(guarded)
        .fetch_all(db)
        .await?)
}

fn deleted_from() -> impl Iterator<Item = &'static str> {
    let below = [
        resources::FORGET,
        acloud_rights::FORGET_MET,
        acloud_rights::FORGET_PENDING,
        acloud_mail::FORGET,
        acloud_apps::FORGET,
        acloud_core::confirmations::FORGET,
    ];
    purge::FORGET
        .into_iter()
        .chain(notices::FORGET)
        .chain(below)
        .filter_map(|statement| {
            let table = statement.strip_prefix("DELETE FROM ")?;
            table.split_whitespace().next()
        })
}

pub async fn tables_that_outlive_deletion(db: &PgPool) -> Result<Vec<String>> {
    let gone: Vec<&str> = deleted_from().chain(GONE_OTHERWISE).collect();
    let left: Vec<String> = sqlx::query_scalar(OUTLIVES_REMOVAL)
        .bind(gone)
        .fetch_all(db)
        .await?;
    Ok(left
        .into_iter()
        .filter(|table| !NOT_THE_APPS.contains(&table.as_str()))
        .collect())
}

const BLOB_IDS: &str = "SELECT id FROM plugin_blobs WHERE plugin_id = $1 ORDER BY id";
const STRAY_BLOB: &str = "INSERT INTO plugin_blobs
    (id, tenant, plugin_id, blob, name, media_type, size, created_at)
    VALUES ($1, 'default', $2, repeat('a', 64), 'stray', 'text/plain', 1,
        extract(epoch FROM now())::bigint)";

pub async fn blob_ids(db: &PgPool, plugin: &str) -> Result<Vec<String>> {
    Ok(sqlx::query_scalar(BLOB_IDS)
        .bind(plugin)
        .fetch_all(db)
        .await?)
}

pub async fn stray_blob(db: &PgPool, plugin: &str, id: &str) -> Result<()> {
    sqlx::query(STRAY_BLOB)
        .bind(id)
        .bind(plugin)
        .execute(db)
        .await?;
    Ok(())
}
