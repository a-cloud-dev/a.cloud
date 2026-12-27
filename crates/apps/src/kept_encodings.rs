use acloud_base::Result;
use sqlx::PgConnection;

use super::assets::StoredAsset;

const KEPT: &str = include_str!("../sql/kept_encodings.sql");

#[derive(sqlx::FromRow)]
pub struct KeptEncoding {
    pub blob_hash: String,
    pub media_type: String,
    pub br_blob_hash: Option<String>,
    pub br_size: Option<i64>,
}

pub async fn kept_encodings(
    c: &mut PgConnection,
    assets: &[&StoredAsset],
) -> Result<Vec<KeptEncoding>> {
    let (hashes, types): (Vec<&str>, Vec<&str>) = assets
        .iter()
        .map(|asset| (asset.blob_hash.as_str(), asset.media_type.as_str()))
        .unzip();
    Ok(sqlx::query_as(KEPT)
        .bind(hashes)
        .bind(types)
        .fetch_all(c)
        .await?)
}
