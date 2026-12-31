use std::collections::BTreeMap;

use acloud_base::Tx;
use acloud_people::By;
use sqlx::PgConnection;

use acloud_base::Result;
use acloud_files::blobs::hold;

use super::door::read_source;
use super::model::PluginArtwork;

#[derive(sqlx::FromRow)]
struct Owned {
    owner: String,
    #[sqlx(flatten)]
    file: PluginArtwork,
}

pub const INSTALLED_ARTWORK: &str = "plugin";

pub fn release_day(unix: i64) -> String {
    jiff::Timestamp::from_second(unix)
        .map(|moment| moment.strftime("%Y-%m-%d").to_string())
        .unwrap_or_default()
}

const LOGO: &str = "SELECT a.app, a.path, a.sha256, a.blob_hash, a.media_type, a.size
    FROM plugins p
    JOIN plugin_artwork a ON a.owner = $1 AND a.app = p.id AND a.path = p.manifest_json->>'icon'
    WHERE p.id = $2";

pub async fn replace(tx: &mut Tx, owner: &str, files: &[PluginArtwork], by: &By<'_>) -> Result<()> {
    let c = tx.conn().await?;
    read_source(c, by).await?;
    sqlx::query("DELETE FROM plugin_artwork WHERE owner = $1")
        .bind(owner)
        .execute(&mut *c)
        .await?;
    for file in files {
        insert_artwork(c, owner, file).await?;
    }
    Ok(())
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
    hold(&mut *tx, &[&file.blob_hash]).await?;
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

pub async fn logo(c: &mut PgConnection, plugin: &str) -> Result<Option<PluginArtwork>> {
    Ok(sqlx::query_as(LOGO)
        .bind(INSTALLED_ARTWORK)
        .bind(plugin)
        .fetch_optional(c)
        .await?)
}

pub async fn list(c: &mut PgConnection, owner: &str) -> Result<Vec<PluginArtwork>> {
    Ok(sqlx::query_as(
        "SELECT app, path, sha256, blob_hash, media_type, size FROM plugin_artwork
         WHERE owner = $1 ORDER BY app, path",
    )
    .bind(owner)
    .fetch_all(c)
    .await?)
}

pub async fn by_owner(c: &mut PgConnection) -> Result<BTreeMap<String, Vec<PluginArtwork>>> {
    let rows: Vec<Owned> = sqlx::query_as(
        "SELECT owner, app, path, sha256, blob_hash, media_type, size FROM plugin_artwork
         ORDER BY owner, app, path",
    )
    .fetch_all(c)
    .await?;
    let mut found: BTreeMap<String, Vec<PluginArtwork>> = BTreeMap::new();
    for Owned { owner, file } in rows {
        found.entry(owner).or_default().push(file);
    }
    Ok(found)
}

pub async fn find(c: &mut PgConnection, sha256: &str) -> Result<Option<PluginArtwork>> {
    Ok(sqlx::query_as(
        "SELECT app, path, sha256, blob_hash, media_type, size FROM plugin_artwork
         WHERE sha256 = $1 LIMIT 1",
    )
    .bind(sha256)
    .fetch_optional(c)
    .await?)
}
