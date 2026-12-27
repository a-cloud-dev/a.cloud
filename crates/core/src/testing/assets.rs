use acloud_apps::{ArtifactRef, StoredAsset};
use sqlx::PgPool;

use super::releases::TestResult;

pub async fn keep_assets(db: &PgPool, of: &ArtifactRef, assets: &[StoredAsset]) -> TestResult {
    for asset in assets {
        let (br, br_size) = asset.br.clone().unzip();
        sqlx::query(
            "INSERT INTO plugin_component_assets
             (plugin_id, digest, variant, path, media_type, blob_hash, size, br_blob_hash, br_size)
             VALUES ($1, $2, 'sealed', $3, $4, $5, $6, $7, $8)",
        )
        .bind(&of.plugin)
        .bind(&of.digest)
        .bind(&asset.path)
        .bind(&asset.media_type)
        .bind(&asset.blob_hash)
        .bind(asset.size)
        .bind(br)
        .bind(br_size)
        .execute(db)
        .await?;
    }
    Ok(())
}
