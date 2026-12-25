use semver::Version;
use sqlx::PgConnection;

use crate::error::Result;
use crate::secret::unix_now;

use super::super::Plugins;
use super::assets::{AssetVariant, LiveAsset};
use super::generations::Generation;

pub const EARLIER_EDITIONS: i64 = 5;
pub const EARLIER_EDITION_SECONDS: i64 = 15 * 60;

const REPLACED: &str = include_str!("../../../sql/plugins/replaced_editions.sql");
const KEEP: &str = include_str!("../../../sql/plugins/keep_editions.sql");
const FORGET: &str = include_str!("../../../sql/plugins/forget_editions.sql");
const SURFACE: &str = include_str!("../../../sql/plugins/earlier_surface.sql");
const ASSET: &str = include_str!("../../../sql/plugins/earlier_asset.sql");
const BUNDLE: &str = include_str!("../../../sql/plugins/earlier_bundle.sql");

#[derive(sqlx::FromRow)]
struct Replaced {
    plugin_id: String,
    old_version: String,
    new_version: Option<String>,
}

impl Replaced {
    fn is_update(&self) -> bool {
        let new = self.new_version.as_deref().map(Version::parse);
        match (Version::parse(&self.old_version), new) {
            (Ok(old), Some(Ok(new))) => new > old,
            _ => false,
        }
    }
}

fn oldest() -> i64 {
    unix_now().saturating_sub(EARLIER_EDITION_SECONDS)
}

pub(super) async fn keep_replaced(tx: &mut PgConnection, generation: &Generation) -> Result<()> {
    let scope = generation.scope.as_str();
    let number = generation.generation;
    let before = number.saturating_sub(1);
    let replaced: Vec<Replaced> = sqlx::query_as(REPLACED)
        .bind(scope)
        .bind(before)
        .bind(number)
        .fetch_all(&mut *tx)
        .await?;
    let is_rollback = generation.rollback_of.is_some();
    let (updated, ended): (Vec<_>, Vec<_>) = replaced
        .into_iter()
        .partition(|one| !is_rollback && one.is_update());
    let ids = |all: Vec<Replaced>| all.into_iter().map(|one| one.plugin_id).collect::<Vec<_>>();
    sqlx::query(KEEP)
        .bind(scope)
        .bind(before)
        .bind(number)
        .bind(unix_now())
        .bind(ids(updated))
        .execute(&mut *tx)
        .await?;
    sqlx::query(FORGET)
        .bind(scope)
        .bind(ids(ended))
        .bind(oldest())
        .bind(EARLIER_EDITIONS)
        .execute(tx)
        .await?;
    Ok(())
}

impl Plugins {
    pub async fn earlier_surface(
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
            .bind(oldest())
            .fetch_optional(&self.db)
            .await?)
    }

    pub async fn earlier_asset(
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
            .bind(oldest())
            .fetch_optional(&self.db)
            .await?)
    }

    pub async fn earlier_bundle(
        &self,
        scope: &str,
        plugin: &str,
        bundle_digest: &str,
    ) -> Result<Option<Vec<u8>>> {
        Ok(sqlx::query_scalar(BUNDLE)
            .bind(scope)
            .bind(plugin)
            .bind(bundle_digest)
            .bind(oldest())
            .fetch_optional(&self.db)
            .await?)
    }
}
