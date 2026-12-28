use std::collections::HashMap;

use serde_json::Value;
use sqlx::postgres::PgRow;
use sqlx::{FromRow, PgConnection, Row};

use acloud_base::Result;

use super::artwork::INSTALLED_ARTWORK;
use super::assets::{AssetVariant, LiveAsset, StoredAsset, store_assets};
use super::earlier::oldest;
use super::resolve::ArtifactRef;

const OPENED: &str = include_str!("../sql/opened_page.sql");
const SURFACE: &str = include_str!("../sql/component_surface.sql");
const ASSET: &str = include_str!("../sql/component_asset.sql");
const EARLIER_SURFACE: &str = include_str!("../sql/earlier_surface.sql");
const EARLIER_ASSET: &str = include_str!("../sql/earlier_asset.sql");
const BUNDLE: &str = include_str!("../sql/component_bundle.sql");
const EARLIER_BUNDLE: &str = include_str!("../sql/earlier_bundle.sql");

#[derive(Clone, Copy, Debug)]
pub struct Edition<'a> {
    pub scope: &'a str,
    pub plugin: &'a str,
    pub assets_digest: &'a str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Coding {
    Brotli,
    Gzip,
}

impl Coding {
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Brotli => "br",
            Self::Gzip => "gzip",
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Bundle {
    pub plain: Vec<u8>,
    pub brotli: Option<Vec<u8>>,
    pub gzip: Option<Vec<u8>>,
}

#[derive(Clone, Debug, PartialEq, Eq, sqlx::FromRow)]
pub struct SentBundle {
    pub bytes: Vec<u8>,
    pub is_encoded: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ComponentPage {
    pub manifest: Value,
    pub bundle: Bundle,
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
         (plugin_id, digest, manifest_json, bundle, bundle_br, bundle_gzip, bundle_digest,
          assets_digest)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8) ON CONFLICT (plugin_id, digest) DO NOTHING",
    )
    .bind(plugin)
    .bind(digest)
    .bind(&page.manifest)
    .bind(&page.bundle.plain)
    .bind(&page.bundle.brotli)
    .bind(&page.bundle.gzip)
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
    pub release: String,
    pub installed_by: Option<i64>,
    pub source: Option<String>,
    pub logo_digest: Option<String>,
}

pub struct Opened {
    pub digest: String,
    pub page: Option<ComponentPageRef>,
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

fn page_version(bundle: &str, assets: Option<&str>) -> String {
    format!("{bundle}.{}", assets.unwrap_or_default())
}

impl ComponentPageRef {
    #[must_use]
    pub fn version(&self) -> String {
        page_version(&self.bundle_digest, self.assets_digest.as_deref())
    }
}

pub async fn page_versions(
    conn: &mut PgConnection,
    pages: &[(&str, &str)],
) -> Result<HashMap<(String, String), String>> {
    let (plugins, digests): (Vec<&str>, Vec<&str>) = pages.iter().copied().unzip();
    let rows: Vec<(String, String, String, Option<String>)> = sqlx::query_as(
        "SELECT p.plugin_id, p.digest, p.bundle_digest, p.assets_digest
         FROM unnest($1::text[], $2::text[]) AS asked (plugin_id, digest)
         JOIN plugin_component_pages p USING (plugin_id, digest)",
    )
    .bind(plugins)
    .bind(digests)
    .fetch_all(conn)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(plugin, digest, bundle, assets)| {
            ((plugin, digest), page_version(&bundle, assets.as_deref()))
        })
        .collect())
}

pub async fn list(c: &mut PgConnection, scope: &str) -> Result<Vec<LivePage>> {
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
    .fetch_all(c)
    .await?)
}

pub async fn opened(
    c: &mut PgConnection,
    (scope, generation): (&str, i64),
    plugin: &str,
) -> Result<Option<Opened>> {
    let found: Option<PgRow> = sqlx::query(OPENED)
        .bind(scope)
        .bind(generation)
        .bind(plugin)
        .bind(INSTALLED_ARTWORK)
        .fetch_optional(c)
        .await?;
    let Some(row) = found else {
        return Ok(None);
    };
    let has_page = row.try_get::<Option<Value>, _>("manifest_json")?.is_some();
    Ok(Some(Opened {
        digest: row.try_get("digest")?,
        page: has_page
            .then(|| ComponentPageRef::from_row(&row))
            .transpose()?,
    }))
}

pub async fn bundle(
    c: &mut PgConnection,
    running: (&str, &ArtifactRef),
    (bundle_digest, coding): (&str, Option<Coding>),
) -> Result<Option<SentBundle>> {
    let (scope, artifact) = running;
    let coding = coding.map(Coding::name);
    let current = sqlx::query_as(BUNDLE)
        .bind(&artifact.plugin)
        .bind(&artifact.digest)
        .bind(bundle_digest)
        .bind(coding)
        .fetch_optional(&mut *c)
        .await?;
    if current.is_some() {
        return Ok(current);
    }
    Ok(sqlx::query_as(EARLIER_BUNDLE)
        .bind(scope)
        .bind(&artifact.plugin)
        .bind(bundle_digest)
        .bind(oldest())
        .bind(coding)
        .fetch_optional(c)
        .await?)
}

pub async fn surface(
    c: &mut PgConnection,
    edition: Edition<'_>,
    surface: &str,
) -> Result<Option<String>> {
    let live = sqlx::query_scalar(SURFACE)
        .bind(edition.scope)
        .bind(edition.plugin)
        .bind(edition.assets_digest)
        .bind(surface)
        .fetch_optional(&mut *c)
        .await?;
    if live.is_some() {
        return Ok(live);
    }
    Ok(sqlx::query_scalar(EARLIER_SURFACE)
        .bind(edition.scope)
        .bind(edition.plugin)
        .bind(edition.assets_digest)
        .bind(surface)
        .bind(oldest())
        .fetch_optional(c)
        .await?)
}

pub async fn live_asset(
    c: &mut PgConnection,
    edition: Edition<'_>,
    variant: AssetVariant,
    path: &str,
) -> Result<Option<LiveAsset>> {
    Ok(sqlx::query_as(ASSET)
        .bind(edition.scope)
        .bind(edition.plugin)
        .bind(edition.assets_digest)
        .bind(variant.name())
        .bind(path)
        .fetch_optional(c)
        .await?)
}

pub async fn earlier_asset(
    c: &mut PgConnection,
    edition: Edition<'_>,
    variant: AssetVariant,
    path: &str,
) -> Result<Option<LiveAsset>> {
    Ok(sqlx::query_as(EARLIER_ASSET)
        .bind(edition.scope)
        .bind(edition.plugin)
        .bind(edition.assets_digest)
        .bind(variant.name())
        .bind(path)
        .bind(oldest())
        .fetch_optional(c)
        .await?)
}
