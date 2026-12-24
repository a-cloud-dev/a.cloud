use serde_json::Value;
use sqlx::PgConnection;

use crate::error::Result;

use super::super::Plugins;
use super::super::artwork::INSTALLED_ARTWORK;
use super::assets::{StoredAsset, store_assets};

#[derive(Clone, Debug, PartialEq)]
pub struct ComponentPage {
    pub manifest: Value,
    pub bundle: Vec<u8>,
    pub bundle_digest: String,
    pub assets_digest: Option<String>,
    pub assets: Vec<StoredAsset>,
}

pub(super) async fn store_page(
    tx: &mut PgConnection,
    plugin: &str,
    digest: &str,
    page: &ComponentPage,
) -> Result<()> {
    sqlx::query(
        "INSERT INTO plugin_component_pages
         (plugin_id, digest, manifest_json, bundle, bundle_digest, assets_digest)
         VALUES ($1, $2, $3, $4, $5, $6) ON CONFLICT (plugin_id, digest) DO NOTHING",
    )
    .bind(plugin)
    .bind(digest)
    .bind(&page.manifest)
    .bind(&page.bundle)
    .bind(&page.bundle_digest)
    .bind(&page.assets_digest)
    .execute(&mut *tx)
    .await?;
    store_assets(tx, plugin, digest, &page.assets).await
}

#[derive(Clone, Debug, PartialEq, sqlx::FromRow)]
pub struct ComponentPageRef {
    #[sqlx(rename = "manifest_json")]
    pub manifest: Value,
    pub bundle_digest: String,
    pub assets_digest: Option<String>,
}

#[derive(Clone, Debug, PartialEq, sqlx::FromRow)]
pub struct LivePage {
    #[sqlx(rename = "plugin_id")]
    pub plugin: String,
    pub digest: String,
    pub generation: i64,
    #[sqlx(rename = "manifest_json")]
    pub manifest: Value,
    pub logo_digest: Option<String>,
    pub apps: Value,
}

impl Plugins {
    pub async fn live_component_pages(&self, scope: &str) -> Result<Vec<LivePage>> {
        Ok(sqlx::query_as(
            "SELECT m.plugin_id, m.digest, m.generation, p.manifest_json, a.sha256 AS logo_digest,
                 coalesce(m.manifest_json -> 'apps', '[]'::jsonb) AS apps
             FROM plugin_component_scopes s
             JOIN plugin_component_live_members m
               ON (m.scope, m.generation) = (s.scope, s.active_generation)
             JOIN plugin_component_pages p ON (p.plugin_id, p.digest) = (m.plugin_id, m.digest)
             JOIN plugins i ON i.id = m.plugin_id
             LEFT JOIN plugin_artwork a
               ON (a.owner, a.app, a.path) = ($2, i.id, i.manifest_json->>'icon')
             WHERE s.scope = $1 ORDER BY m.plugin_id",
        )
        .bind(scope)
        .bind(INSTALLED_ARTWORK)
        .fetch_all(&self.db)
        .await?)
    }

    pub async fn component_page(
        &self,
        plugin: &str,
        digest: &str,
    ) -> Result<Option<ComponentPageRef>> {
        Ok(sqlx::query_as(
            "SELECT manifest_json, bundle_digest, assets_digest FROM plugin_component_pages
             WHERE plugin_id = $1 AND digest = $2",
        )
        .bind(plugin)
        .bind(digest)
        .fetch_optional(&self.db)
        .await?)
    }

    pub async fn component_bundle(
        &self,
        plugin: &str,
        digest: &str,
        bundle_digest: &str,
    ) -> Result<Option<Vec<u8>>> {
        Ok(sqlx::query_scalar(
            "SELECT bundle FROM plugin_component_pages
             WHERE plugin_id = $1 AND digest = $2 AND bundle_digest = $3",
        )
        .bind(plugin)
        .bind(digest)
        .bind(bundle_digest)
        .fetch_optional(&self.db)
        .await?)
    }
}
