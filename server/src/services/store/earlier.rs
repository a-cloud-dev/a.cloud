use std::collections::BTreeSet;

use acloud_api::{AdminAppVersionView, StorePermission};
use acloud_apps::{ArtifactRef, ComponentEdge, InstalledComponent};
use acloud_base::{Db, Error, Result};
use acloud_plugins::PluginManifest;

use super::agreed::edges;
use super::connections::{Connected, Wiring, connect};
use super::order::{Order, OrderedCode};
use super::standing::Standing;
use super::views::{declared, described};

pub(crate) fn versions(standing: &Standing, app: &str, language: &str) -> Vec<AdminAppVersionView> {
    let rows = standing.releases.iter().filter(|row| row.plugin == app);
    let mut versions: Vec<AdminAppVersionView> = rows
        .map(|row| AdminAppVersionView {
            is_current: standing.is_active(row),
            permissions: described(declared_by(row), language),
            connections: connected(standing, row, language).connections,
            digest: row.digest.clone(),
            version: row.version.clone(),
        })
        .collect();
    versions.sort_by(|a, b| b.version.cmp(&a.version));
    versions
}

pub(crate) struct Earlier {
    release: InstalledComponent,
    source: Option<String>,
    permissions: BTreeSet<StorePermission>,
    connected: Connected,
}

pub(crate) fn earlier(
    standing: &Standing,
    app: &str,
    digest: &str,
    language: &str,
) -> Option<Earlier> {
    let release = standing.release(app, digest)?;
    Some(Earlier {
        source: standing.app(app)?.source_registry_id.clone(),
        permissions: declared_by(release),
        connected: connected(standing, release, language),
        release: release.clone(),
    })
}

impl Earlier {
    pub(crate) fn is_agreed(
        &self,
        permissions: &BTreeSet<StorePermission>,
        connections: &BTreeSet<ComponentEdge>,
    ) -> bool {
        *permissions == self.permissions && *connections == edges(&self.connected.connections)
    }

    pub(crate) fn blocked(&self) -> Option<String> {
        self.connected.unresolved()
    }

    pub(crate) async fn order(self, db: &Db, revision: i64) -> Result<Order> {
        let row = self.release;
        let wanted = [ArtifactRef::new(row.plugin.clone(), row.digest.clone())];
        let stored = acloud_apps::blobs(&mut *db.connection().await?, &wanted).await?;
        let blob = stored.into_iter().next().ok_or(Error::NotFound)?;
        Ok(Order {
            plugin: row.plugin,
            version: row.version,
            digest: row.digest,
            authority: row.authority,
            manifest: row.manifest,
            imports: row.imports,
            exports: row.exports,
            source: self.source,
            permissions: self.permissions.into_iter().collect(),
            connections: edges(&self.connected.connections).into_iter().collect(),
            subscriptions: None,
            revision,
            migrations: Vec::new(),
            artwork: None,
            page: None,
            page_files: Vec::new(),
            code: OrderedCode::Stored(blob.blob_hash),
        })
    }
}

fn connected(standing: &Standing, row: &InstalledComponent, language: &str) -> Connected {
    let wiring = Wiring {
        plugin: &row.plugin,
        digest: &row.digest,
        imports: &row.imports,
        exports: &row.exports,
        manifest: &row.manifest,
        language,
    };
    connect(standing, &wiring)
}

fn declared_by(row: &InstalledComponent) -> BTreeSet<StorePermission> {
    serde_json::from_value::<PluginManifest>(row.manifest.clone())
        .map(|manifest| declared(&manifest))
        .unwrap_or_default()
}
