use std::collections::{HashMap, HashSet};
use std::path::Path;

use acloud_store::{Checked, TableEntry};
use serde_json::Value;
use sqlx::{Connection, PgConnection, Postgres, Transaction};
use tokio::io::AsyncReadExt;

use super::dump::TABLES;
use super::secure::write_private;
use super::{
    AppKey, Backups, FORMAT, Manifest, Restored, TABLES_DIR, fingerprint, key_path, manifest_path,
    table_path,
};
use crate::{Error, Result};

const CHUNK: usize = 1 << 20;
const REPLACED_AT_RESTORE: [&str; 11] = [
    "settings",
    "dead_blobs",
    "migrations",
    "iam_rules",
    "exposure_policies",
    "network_zones",
    "plugin_registries",
    "plugin_author_replacements",
    "plugin_withdrawals",
    "plugin_component_authorities",
    "plugin_component_scopes",
];

const EDGES: &str = "SELECT c.conrelid::regclass::text, c.confrelid::regclass::text FROM pg_constraint c \
     WHERE c.contype = 'f' AND c.connamespace = 'public'::regnamespace AND c.conrelid <> c.confrelid \
     AND NOT c.condeferrable";

const IDENTITIES: &str = "SELECT c.relname::text, a.attname::text FROM pg_attribute a \
     JOIN pg_class c ON c.oid = a.attrelid JOIN pg_namespace n ON n.oid = c.relnamespace \
     WHERE n.nspname = 'public' AND a.attidentity <> '' AND NOT a.attisdropped";

fn load_order(tables: &[String], edges: &[(String, String)]) -> Vec<String> {
    let known: HashSet<&String> = tables.iter().collect();
    let mut waiting: HashMap<&str, HashSet<&str>> = tables
        .iter()
        .map(|name| (name.as_str(), HashSet::new()))
        .collect();
    for (child, parent) in edges {
        if known.contains(child) && known.contains(parent) {
            waiting
                .entry(child.as_str())
                .or_default()
                .insert(parent.as_str());
        }
    }
    let mut order: Vec<String> = Vec::with_capacity(tables.len());
    while order.len() < tables.len() {
        let mut ready: Vec<&str> = waiting
            .iter()
            .filter(|(name, parents)| {
                !order.iter().any(|done| done == *name)
                    && parents
                        .iter()
                        .all(|parent| order.iter().any(|done| done == parent))
            })
            .map(|(name, _)| *name)
            .collect();
        if ready.is_empty() {
            break;
        }
        ready.sort_unstable();
        order.extend(ready.into_iter().map(str::to_owned));
    }
    order
}

async fn require_known(conn: &mut PgConnection, manifest: &Manifest) -> Result<()> {
    let known: Vec<String> = sqlx::query_scalar(TABLES).fetch_all(conn).await?;
    let is_known = |table: &TableEntry| known.contains(&table.name);
    if !manifest.tables.iter().all(is_known) {
        return Err(Error::invalid(
            "backup",
            "it names a table that this version does not have",
        ));
    }
    Ok(())
}

async fn require_empty(conn: &mut PgConnection, manifest: &Manifest) -> Result<()> {
    for table in &manifest.tables {
        if REPLACED_AT_RESTORE.contains(&table.name.as_str()) {
            continue;
        }
        let rows: i64 = sqlx::query_scalar(&format!("SELECT count(*) FROM \"{}\"", table.name))
            .fetch_one(&mut *conn)
            .await?;
        if rows > 0 {
            return Err(Error::invalid(
                "backup",
                format!(
                    "table {} is not empty; restore needs an empty instance",
                    table.name
                ),
            ));
        }
    }
    Ok(())
}

async fn verify_file(dir: &Path, table: &TableEntry) -> Result<()> {
    let mut file = tokio::fs::File::open(table_path(dir, &table.name)).await?;
    let mut hasher = blake3::Hasher::new();
    let mut buffer = vec![0_u8; CHUNK];
    loop {
        let read = file.read(&mut buffer).await?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    if hasher.finalize().to_hex().as_str() == table.blake3 {
        Ok(())
    } else {
        Err(Error::invalid(
            "backup",
            format!("table {} is corrupt", table.name),
        ))
    }
}

async fn load_table(conn: &mut PgConnection, dir: &Path, name: &str) -> Result<()> {
    let mut file = tokio::fs::File::open(table_path(dir, name)).await?;
    let mut copy = conn
        .copy_in_raw(format!("COPY \"{name}\" FROM STDIN (FORMAT binary)").as_str())
        .await?;
    let mut buffer = vec![0_u8; CHUNK];
    loop {
        let read = file.read(&mut buffer).await?;
        if read == 0 {
            break;
        }
        copy.send(&buffer[..read]).await?;
    }
    copy.finish().await?;
    Ok(())
}

async fn read_manifest(dir: &Path) -> Result<Manifest> {
    let text = tokio::fs::read(manifest_path(dir)).await?;
    let manifest: Manifest = serde_json::from_slice(&text)
        .map_err(|_| Error::invalid("backup", "the manifest cannot be read"))?;
    if manifest.format != FORMAT {
        return Err(Error::invalid("backup", "unknown backup format"));
    }
    Ok(manifest)
}

async fn guard(conn: &mut PgConnection, dir: &Path, manifest: &Manifest) -> Result<Checked> {
    let known: Vec<i64> =
        sqlx::query_scalar("SELECT version FROM _sqlx_migrations ORDER BY version")
            .fetch_all(&mut *conn)
            .await?;
    if known != manifest.migrations {
        return Err(Error::invalid(
            "backup",
            "the backup was made by another version of the schema",
        ));
    }
    require_known(conn, manifest).await?;
    require_empty(conn, manifest).await?;
    for table in &manifest.tables {
        verify_file(dir, table).await?;
    }
    Ok(acloud_store::check(&dir.join(TABLES_DIR), &manifest.plugin_tables).await?)
}

async fn load_all(conn: &mut PgConnection, dir: &Path, manifest: &Manifest) -> Result<i64> {
    let mut tx = conn.begin().await?;
    sqlx::query("SET LOCAL statement_timeout = 0")
        .execute(&mut *tx)
        .await?;
    sqlx::query("SET CONSTRAINTS ALL DEFERRED")
        .execute(&mut *tx)
        .await?;
    let names: Vec<String> = manifest
        .tables
        .iter()
        .map(|table| table.name.clone())
        .collect();
    let edges: Vec<(String, String)> = sqlx::query_as(EDGES).fetch_all(&mut *tx).await?;
    let order = load_order(&names, &edges);
    if order.len() != names.len() {
        return Err(Error::invalid(
            "backup",
            "the tables depend on each other in a cycle; make one foreign key of the cycle DEFERRABLE",
        ));
    }
    switch_user_triggers(&mut tx, &names, "DISABLE").await?;
    let accepted = acloud_apps::index_age::accepted(&mut tx).await?;
    clear_replaced(&mut tx, &names).await?;
    for name in &order {
        load_table(&mut tx, dir, name).await?;
    }
    reset_sequences(&mut tx).await?;
    sqlx::query("SET CONSTRAINTS ALL IMMEDIATE")
        .execute(&mut *tx)
        .await?;
    let rows = verify_counts(&mut tx, manifest).await?;
    finish(tx, &names, &accepted).await?;
    Ok(rows)
}

async fn clear_replaced(conn: &mut PgConnection, names: &[String]) -> Result<()> {
    let replaced: Vec<&str> = REPLACED_AT_RESTORE
        .iter()
        .copied()
        .filter(|replaced| names.iter().any(|name| name == replaced))
        .collect();
    if !replaced.is_empty() {
        let list = replaced
            .iter()
            .map(|name| format!("\"{name}\""))
            .collect::<Vec<_>>()
            .join(", ");
        sqlx::query(&format!("TRUNCATE {list} CASCADE"))
            .execute(conn)
            .await?;
    }
    Ok(())
}

async fn finish(
    mut tx: Transaction<'_, Postgres>,
    names: &[String],
    accepted: &Value,
) -> Result<()> {
    sqlx::query("SELECT registries_start_anew($1)")
        .bind(accepted)
        .execute(&mut *tx)
        .await?;
    switch_user_triggers(&mut tx, names, "ENABLE").await?;
    acloud_base::rights::advance(&mut tx).await?;
    acloud_people::managers::end_keys_of_a_backup(&mut tx).await?;
    sqlx::query("SELECT read_feeds_start_anew()")
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(())
}

async fn switch_user_triggers(
    conn: &mut PgConnection,
    names: &[String],
    switch: &str,
) -> Result<()> {
    for name in names {
        sqlx::query(&format!("ALTER TABLE \"{name}\" {switch} TRIGGER USER"))
            .execute(&mut *conn)
            .await?;
    }
    Ok(())
}

async fn key_to_install(
    dir: &Path,
    manifest: &Manifest,
    key: AppKey<'_>,
) -> Result<Option<String>> {
    if !manifest.key_included {
        if fingerprint(key.value) == manifest.key_fingerprint {
            return Ok(None);
        }
        return Err(Error::invalid(
            "backup",
            format!(
                "this backup does not contain the application key; set APP_KEY to the key of the original instance (fingerprint {})",
                manifest.key_fingerprint
            ),
        ));
    }
    let stored = tokio::fs::read_to_string(key_path(dir))
        .await?
        .trim()
        .to_owned();
    if fingerprint(&stored) != manifest.key_fingerprint {
        return Err(Error::invalid(
            "backup",
            "the application key in the backup is damaged",
        ));
    }
    if key.from_environment && fingerprint(key.value) != manifest.key_fingerprint {
        return Err(Error::invalid(
            "backup",
            "APP_KEY of this instance differs from the key of the backup; unset APP_KEY to use the backup's key",
        ));
    }
    Ok((!key.from_environment).then_some(stored))
}

impl Backups {
    pub async fn restore(&self, dir: &Path, key: AppKey<'_>) -> Result<Restored> {
        let manifest = read_manifest(dir).await?;
        let install = key_to_install(dir, &manifest, key).await?;
        let mut conn = self.db.acquire().await?;
        let checked = guard(&mut conn, dir, &manifest).await?;
        self.restore_blobs(dir).await?;
        let rows = load_all(&mut conn, dir, &manifest).await?;
        acloud_store::restore(&self.db, checked).await?;
        self.remember_restored_backup(&manifest).await;
        if let Some(value) = install {
            write_private(&self.data.join("app.key"), value.as_bytes())?;
        }
        Ok(Restored {
            tables: manifest.tables.len(),
            rows,
            blobs: manifest.blob_count,
        })
    }
}

async fn reset_sequences(conn: &mut PgConnection) -> Result<()> {
    let identities: Vec<(String, String)> =
        sqlx::query_as(IDENTITIES).fetch_all(&mut *conn).await?;
    for (table, column) in identities {
        sqlx::query(&format!(
            "SELECT setval(pg_get_serial_sequence('\"{table}\"', '{column}'), \
             GREATEST((SELECT COALESCE(max(\"{column}\"), 0) FROM \"{table}\"), 1), \
             (SELECT count(*) > 0 FROM \"{table}\"))"
        ))
        .fetch_one(&mut *conn)
        .await?;
    }
    Ok(())
}

async fn verify_counts(conn: &mut PgConnection, manifest: &Manifest) -> Result<i64> {
    let mut total = 0;
    for table in &manifest.tables {
        let rows: i64 = sqlx::query_scalar(&format!("SELECT count(*) FROM \"{}\"", table.name))
            .fetch_one(&mut *conn)
            .await?;
        if rows != table.rows {
            return Err(Error::invalid(
                "backup",
                format!(
                    "table {} restored {rows} rows instead of {}",
                    table.name, table.rows
                ),
            ));
        }
        total += rows;
    }
    Ok(total)
}

#[cfg(test)]
mod tests {
    use super::load_order;

    #[test]
    fn parents_load_before_children() {
        let tables: Vec<String> = ["shares", "nodes", "users", "groups"]
            .into_iter()
            .map(str::to_owned)
            .collect();
        let edges = vec![
            ("nodes".to_owned(), "users".to_owned()),
            ("shares".to_owned(), "nodes".to_owned()),
            ("shares".to_owned(), "groups".to_owned()),
        ];
        let order = load_order(&tables, &edges);
        let position = |name: &str| order.iter().position(|item| item == name).unwrap();
        assert_eq!(order.len(), 4);
        assert!(position("users") < position("nodes"));
        assert!(position("nodes") < position("shares"));
        assert!(position("groups") < position("shares"));
    }
}
