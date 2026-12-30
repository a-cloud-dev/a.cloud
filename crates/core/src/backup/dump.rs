use std::path::Path;

use futures_util::StreamExt;
use sqlx::{Connection, PgConnection};
use tokio::io::AsyncWriteExt;

use acloud_store::TableEntry;

use super::secure::{lock_down, private_directory, write_private};
use super::{
    AppKey, Backups, FORMAT, Manifest, TABLES_DIR, fingerprint, key_path, manifest_path, table_path,
};
use crate::secret::unix_now;
use crate::{Error, Result};

pub(super) const TABLES: &str = "SELECT c.relname::text FROM pg_class c JOIN pg_namespace n ON n.oid = c.relnamespace \
     WHERE n.nspname = 'public' AND c.relkind = 'r' AND c.relpersistence = 'p' \
     AND c.relname NOT IN ('_sqlx_migrations', 'plugin_rights_revision', 'plugin_rights_nodes', \
     'upload_reservations', 'loose_pieces', 'open_uploads', 'upload_pieces', 'plugin_rewrites', \
     'cloud_servers') \
     ORDER BY c.relname";

const NODES: &str = "WITH RECURSIVE d AS (SELECT id, 0 AS depth FROM nodes WHERE parent_id IS NULL \
     UNION ALL SELECT n.id, d.depth + 1 FROM nodes n JOIN d ON n.parent_id = d.id) \
     SELECT n.* FROM nodes n JOIN d ON d.id = n.id ORDER BY d.depth, n.id";

const BLOBS: &str = "SELECT blob FROM (SELECT blob FROM nodes WHERE blob IS NOT NULL \
     UNION SELECT blob FROM versions \
     UNION SELECT blob_hash FROM plugin_component_artifacts \
     UNION SELECT blob FROM plugin_blobs UNION SELECT blob_hash FROM plugin_artwork \
     UNION SELECT blob_hash FROM plugin_component_assets \
     UNION SELECT blob_hash FROM plugin_component_files \
     UNION SELECT br_blob_hash FROM plugin_component_assets WHERE br_blob_hash IS NOT NULL) b ORDER BY blob";

fn copy_statement(table: &str) -> String {
    let query = if table == "nodes" {
        format!("({NODES})")
    } else {
        format!("\"{table}\"")
    };
    format!("COPY {query} TO STDOUT (FORMAT binary)")
}

async fn dump_table(conn: &mut PgConnection, dir: &Path, table: &str) -> Result<TableEntry> {
    let path = table_path(dir, table);
    let mut file = tokio::fs::File::create(&path).await?;
    let mut hasher = blake3::Hasher::new();
    let mut bytes = 0_u64;
    let mut stream = conn.copy_out_raw(copy_statement(table).as_str()).await?;
    while let Some(chunk) = stream.next().await {
        let chunk = chunk?;
        hasher.update(&chunk);
        bytes += u64::try_from(chunk.len()).unwrap_or(0);
        file.write_all(&chunk).await?;
    }
    drop(stream);
    file.sync_all().await?;
    let rows: i64 = sqlx::query_scalar(&format!("SELECT count(*) FROM \"{table}\""))
        .fetch_one(&mut *conn)
        .await?;
    Ok(TableEntry {
        name: table.to_owned(),
        rows,
        bytes,
        blake3: hasher.finalize().to_hex().to_string(),
    })
}

struct Snapshot {
    migrations: Vec<i64>,
    tables: Vec<TableEntry>,
    plugin_tables: Vec<TableEntry>,
    hashes: Vec<String>,
}

impl Backups {
    async fn snapshot(&self, dir: &Path) -> Result<Snapshot> {
        let mut conn = self.db.acquire().await?;
        let mut tx = conn.begin().await?;
        sqlx::query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ, READ ONLY")
            .execute(&mut *tx)
            .await?;
        sqlx::query("SET LOCAL statement_timeout = 0")
            .execute(&mut *tx)
            .await?;
        let migrations: Vec<i64> =
            sqlx::query_scalar("SELECT version FROM _sqlx_migrations ORDER BY version")
                .fetch_all(&mut *tx)
                .await?;
        let names: Vec<String> = sqlx::query_scalar(TABLES).fetch_all(&mut *tx).await?;
        let mut tables = Vec::with_capacity(names.len());
        for name in &names {
            tables.push(dump_table(&mut tx, dir, name).await?);
        }
        let plugin_tables = acloud_store::dump(&mut tx, &dir.join(TABLES_DIR)).await?;
        let hashes: Vec<String> = sqlx::query_scalar(BLOBS).fetch_all(&mut *tx).await?;
        tx.rollback().await?;
        Ok(Snapshot {
            migrations,
            tables,
            plugin_tables,
            hashes,
        })
    }

    pub async fn create(&self, dir: &Path, key: AppKey<'_>) -> Result<Manifest> {
        if tokio::fs::try_exists(manifest_path(dir)).await? {
            return Err(Error::invalid(
                "backup",
                "the directory already holds a backup",
            ));
        }
        let _hold = self.hold_sweep().await?;
        private_directory(dir)?;
        private_directory(&dir.join("tables"))?;
        let Snapshot {
            migrations,
            tables,
            plugin_tables,
            hashes,
        } = self.snapshot(dir).await?;
        let blob_bytes = self.copy_blobs(dir, &hashes).await?;
        let manifest = Manifest {
            format: FORMAT,
            created_at: unix_now(),
            migrations,
            tables,
            plugin_tables,
            blob_count: u64::try_from(hashes.len()).unwrap_or(0),
            blob_bytes,
            key_fingerprint: fingerprint(key.value),
            key_included: !key.from_environment,
        };
        self.finish(dir, key, manifest).await
    }
}

impl Backups {
    async fn finish(&self, dir: &Path, key: AppKey<'_>, manifest: Manifest) -> Result<Manifest> {
        if !key.from_environment {
            write_private(&key_path(dir), key.value.as_bytes())?;
        }
        let text = serde_json::to_vec_pretty(&manifest)
            .map_err(|error| Error::Io(std::io::Error::other(error)))?;
        write_private(&manifest_path(dir), &text)?;
        lock_down(dir)?;
        self.record(&manifest).await;

        Ok(manifest)
    }

    pub(super) async fn remember_restored_backup(&self, manifest: &Manifest) {
        if manifest
            .tables
            .iter()
            .any(|table| table.name == "backup_runs")
        {
            self.record(manifest).await;
        }
    }

    async fn record(&self, manifest: &Manifest) {
        let recorded = sqlx::query(
            "INSERT INTO backup_runs (finished_at, blob_count, blob_bytes) VALUES ($1, $2, $3)",
        )
        .bind(manifest.created_at)
        .bind(i64::try_from(manifest.blob_count).unwrap_or(0))
        .bind(i64::try_from(manifest.blob_bytes).unwrap_or(0))
        .execute(&self.db)
        .await;
        if let Err(error) = recorded {
            tracing::warn!(%error, "the backup was written but could not be recorded");
        }
    }
}
