use sqlx::PgConnection;

use crate::blobs::LOCK_BLOB;
use crate::error::Result;

use super::Plugins;
use super::model::PluginArtwork;

pub const INSTALLED_ARTWORK: &str = "plugin";

pub fn release_day(unix: i64) -> String {
    chrono::DateTime::from_timestamp(unix, 0)
        .map(|moment| moment.format("%Y-%m-%d").to_string())
        .unwrap_or_default()
}

const LOGO: &str = "SELECT a.app, a.path, a.sha256, a.blob_hash, a.media_type, a.size
    FROM plugins p
    JOIN plugin_artwork a ON a.owner = $1 AND a.app = p.id AND a.path = p.manifest_json->>'icon'
    WHERE p.id = $2";

impl Plugins {
    pub async fn logo(&self, plugin: &str) -> Result<Option<PluginArtwork>> {
        Ok(sqlx::query_as(LOGO)
            .bind(INSTALLED_ARTWORK)
            .bind(plugin)
            .fetch_optional(&self.db)
            .await?)
    }

    pub async fn replace_artwork(&self, owner: &str, files: &[PluginArtwork]) -> Result<()> {
        let mut tx = self.db.begin().await?;
        sqlx::query("DELETE FROM plugin_artwork WHERE owner = $1")
            .bind(owner)
            .execute(&mut *tx)
            .await?;
        for file in files {
            insert_artwork(&mut tx, owner, file).await?;
        }
        tx.commit().await?;
        Ok(())
    }

    pub async fn list_artwork(&self, owner: &str) -> Result<Vec<PluginArtwork>> {
        Ok(sqlx::query_as(
            "SELECT app, path, sha256, blob_hash, media_type, size FROM plugin_artwork
             WHERE owner = $1 ORDER BY app, path",
        )
        .bind(owner)
        .fetch_all(&self.db)
        .await?)
    }

    pub async fn artwork(&self, sha256: &str) -> Result<Option<PluginArtwork>> {
        Ok(sqlx::query_as(
            "SELECT app, path, sha256, blob_hash, media_type, size FROM plugin_artwork
             WHERE sha256 = $1 LIMIT 1",
        )
        .bind(sha256)
        .fetch_optional(&self.db)
        .await?)
    }
}

pub(super) async fn replace_app_artwork(
    tx: &mut PgConnection,
    app: &str,
    files: &[PluginArtwork],
) -> Result<()> {
    sqlx::query("DELETE FROM plugin_artwork WHERE owner = $1 AND app = $2")
        .bind(INSTALLED_ARTWORK)
        .bind(app)
        .execute(&mut *tx)
        .await?;
    for file in files {
        insert_artwork(tx, INSTALLED_ARTWORK, file).await?;
    }
    Ok(())
}

async fn insert_artwork(tx: &mut PgConnection, owner: &str, file: &PluginArtwork) -> Result<()> {
    sqlx::query(LOCK_BLOB)
        .bind(&file.blob_hash)
        .fetch_one(&mut *tx)
        .await?;
    sqlx::query(
        "INSERT INTO plugin_artwork (owner, app, path, sha256, blob_hash, media_type, size)
         VALUES ($1, $2, $3, $4, $5, $6, $7) ON CONFLICT DO NOTHING",
    )
    .bind(owner)
    .bind(&file.app)
    .bind(&file.path)
    .bind(&file.sha256)
    .bind(&file.blob_hash)
    .bind(&file.media_type)
    .bind(file.size)
    .execute(&mut *tx)
    .await?;
    Ok(())
}
