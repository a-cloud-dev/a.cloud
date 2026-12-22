use sqlx::PgConnection;

use crate::error::Result;

use super::super::Plugins;

const SURFACE: &str = include_str!("../../../sql/plugins/component_surface.sql");
const ASSET: &str = include_str!("../../../sql/plugins/component_asset.sql");

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AssetVariant {
    Sealed,
    Open,
}

impl AssetVariant {
    pub fn name(self) -> &'static str {
        match self {
            Self::Sealed => "sealed",
            Self::Open => "open",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoredAsset {
    pub variant: AssetVariant,
    pub path: String,
    pub media_type: String,
    pub blob_hash: String,
    pub size: i64,
    pub br: Option<(String, i64)>,
}

#[derive(Clone, Debug, PartialEq, Eq, sqlx::FromRow)]
pub struct LiveAsset {
    pub media_type: String,
    pub blob_hash: String,
    pub size: i64,
    pub br_blob_hash: Option<String>,
    pub br_size: Option<i64>,
}

pub(super) async fn store_assets(
    tx: &mut PgConnection,
    plugin: &str,
    digest: &str,
    assets: &[StoredAsset],
) -> Result<()> {
    for asset in assets {
        sqlx::query(
            "INSERT INTO plugin_component_assets
             (plugin_id, digest, variant, path, media_type, blob_hash, size, br_blob_hash, br_size)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9) ON CONFLICT DO NOTHING",
        )
        .bind(plugin)
        .bind(digest)
        .bind(asset.variant.name())
        .bind(&asset.path)
        .bind(&asset.media_type)
        .bind(&asset.blob_hash)
        .bind(asset.size)
        .bind(asset.br.as_ref().map(|(hash, _)| hash))
        .bind(asset.br.as_ref().map(|(_, size)| size))
        .execute(&mut *tx)
        .await?;
    }
    Ok(())
}

impl Plugins {
    pub async fn live_surface(
        &self,
        scope: &str,
        plugin: &str,
        assets_digest: &str,
        surface: &str,
    ) -> Result<Option<String>> {
        Ok(sqlx::query_scalar(SURFACE)
            .bind(scope)
            .bind(plugin)
            .bind(assets_digest)
            .bind(surface)
            .fetch_optional(&self.db)
            .await?)
    }

    pub async fn live_asset(
        &self,
        scope: &str,
        plugin: &str,
        assets_digest: &str,
        variant: AssetVariant,
        path: &str,
    ) -> Result<Option<LiveAsset>> {
        Ok(sqlx::query_as(ASSET)
            .bind(scope)
            .bind(plugin)
            .bind(assets_digest)
            .bind(variant.name())
            .bind(path)
            .fetch_optional(&self.db)
            .await?)
    }
}
