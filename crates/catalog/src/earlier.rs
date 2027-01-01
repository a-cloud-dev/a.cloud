use std::collections::BTreeSet;

use acloud_api::{AdminAppVersionView, AppVersionFault, StorePermission};
use acloud_apps::{Code, ComponentEdge, Install, InstalledComponent};
use acloud_base::{Error, Result};
use acloud_files::blobs::Blobs;
use acloud_plugins::PluginManifest;
use futures_util::future::join_all;

use super::agreed::edges;
use super::connections::{Connected, Wiring, connect};
use super::permissions::{declared, described};
use super::standing::Standing;
use super::stored::{Intact, PackageFault, examined};

pub async fn versions(
    standing: &Standing,
    (blobs, intact): (&Blobs, &Intact),
    app: &str,
    language: &str,
) -> Vec<AdminAppVersionView> {
    let rows = standing.releases.iter().filter(|row| row.plugin == app);
    let listed = rows.map(async |row| {
        let permissions = declared_by(row);
        let package = match permissions {
            None => Some(PackageFault::Damaged),
            Some(_) => intact.fault(blobs, &row.blob_hash).await,
        };
        let is_current = standing.is_active(row);
        let mut connected = connected(standing, row, language);
        let connections = std::mem::take(&mut connected.connections);
        let gap = connected.unresolved();
        let gap = gap.filter(|_| !is_current && package.is_none());
        AdminAppVersionView {
            is_current,
            unusable: package
                .map(PackageFault::code)
                .or((!is_current && standing.is_withdrawn(row))
                    .then_some(AppVersionFault::Withdrawn))
                .or(gap.as_ref().map(|gap| gap.fault)),
            blocked_by: gap.map(|gap| gap.apps).unwrap_or_default(),
            permissions: described(permissions.unwrap_or_default(), language),
            connections,
            digest: row.digest.clone(),
            version: row.version.clone(),
        }
    });
    let mut versions = join_all(listed).await;
    versions.sort_by(|a, b| b.version.cmp(&a.version));
    versions
}

pub struct Earlier {
    release: InstalledComponent,
    source: Option<String>,
    permissions: Option<BTreeSet<StorePermission>>,
    connections: BTreeSet<ComponentEdge>,
    lacking: Option<String>,
}

pub fn earlier(standing: &Standing, app: &str, digest: &str, language: &str) -> Option<Earlier> {
    let release = standing.release(app, digest)?;
    let source = standing.app(app)?.source_registry_id.clone();
    let connected = connected(standing, release, language);
    Some(Earlier::of(release.clone(), source, connected))
}

impl Earlier {
    fn of(release: InstalledComponent, source: Option<String>, connected: Connected) -> Self {
        Self {
            permissions: declared_by(&release),
            source,
            connections: edges(&connected.connections),
            lacking: connected.unresolved().map(|gap| gap.reason),
            release,
        }
    }

    pub fn is_agreed(
        &self,
        permissions: &BTreeSet<StorePermission>,
        connections: &BTreeSet<ComponentEdge>,
    ) -> bool {
        self.permissions.as_ref() == Some(permissions) && *connections == self.connections
    }

    pub fn blocked(&self) -> Option<String> {
        let unreadable = self.permissions.is_none();
        let unreadable = unreadable.then(|| PackageFault::Damaged.reason().to_owned());
        unreadable.or_else(|| self.lacking.clone())
    }

    pub async fn order(self, blobs: &Blobs, revision: i64) -> Result<Install> {
        let refused = |fault: PackageFault| Error::invalid("plugin", fault.reason());
        let damaged = || refused(PackageFault::Damaged);
        let permissions = self.permissions.ok_or_else(damaged)?;
        let row = self.release;
        if let Some(fault) = examined(blobs, &row.blob_hash).await? {
            return Err(refused(fault));
        }
        Ok(Install {
            plugin: row.plugin,
            version: row.version,
            is_in_development: false,
            digest: row.digest,
            authority: row.authority,
            author: None,
            manifest: row.manifest,
            imports: row.imports,
            exports: row.exports,
            source: self.source,
            permissions: permissions
                .into_iter()
                .map(|wanted| (wanted.capability, wanted.resource))
                .collect(),
            connections: self.connections.into_iter().collect(),
            subscriptions: None,
            revision,
            migrations: Vec::new(),
            artwork: None,
            page: None,
            page_files: Vec::new(),
            package_files: Vec::new(),
            code: Code::Stored(row.blob_hash),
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

fn declared_by(row: &InstalledComponent) -> Option<BTreeSet<StorePermission>> {
    serde_json::from_value::<PluginManifest>(row.manifest.clone())
        .ok()
        .map(|manifest| declared(&manifest))
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;

    fn kept(manifest: Value) -> Earlier {
        let release = InstalledComponent {
            plugin: "notes".to_owned(),
            digest: "1".to_owned(),
            blob_hash: String::new(),
            version: "1.0.0".to_owned(),
            authority: String::new(),
            author_key: None,
            is_authority_trusted: true,
            is_enabled: true,
            registry_id: None,
            manifest,
            imports: Vec::new(),
            exports: Vec::new(),
        };
        Earlier::of(release, None, Connected::default())
    }

    #[test]
    fn a_version_whose_manifest_cannot_be_read_is_blocked_and_never_agreed_to() {
        let unreadable = kept(json!({ "id": "notes", "capabilities": "everything" }));

        assert!(unreadable.blocked().is_some());
        assert!(!unreadable.is_agreed(&BTreeSet::new(), &BTreeSet::new()));
    }

    #[test]
    fn a_version_that_asks_for_nothing_can_be_agreed_to() {
        let readable = kept(json!({
            "id": "notes", "name": "Notes", "version": "1.0.0",
            "runtime": "component", "entry": "notes.wasm",
        }));

        assert_eq!(readable.blocked(), None);
        assert!(readable.is_agreed(&BTreeSet::new(), &BTreeSet::new()));
    }
}
