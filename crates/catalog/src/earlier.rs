use std::collections::BTreeSet;

use acloud_api::{AdminAppVersionView, StorePermission};
use acloud_apps::{ArtifactRef, Code, ComponentEdge, Install, InstalledComponent};
use acloud_base::{Db, Error, Result};
use acloud_plugins::PluginManifest;

use super::agreed::edges;
use super::connections::{Connected, Wiring, connect};
use super::standing::Standing;
use super::views::{declared, described};

const UNREADABLE: &str = "what this version may do cannot be read, so it is not installed";

pub fn versions(standing: &Standing, app: &str, language: &str) -> Vec<AdminAppVersionView> {
    let rows = standing.releases.iter().filter(|row| row.plugin == app);
    let mut versions: Vec<AdminAppVersionView> = rows
        .map(|row| AdminAppVersionView {
            is_current: standing.is_active(row),
            permissions: described(declared_by(row).unwrap_or_default(), language),
            connections: connected(standing, row, language).connections,
            digest: row.digest.clone(),
            version: row.version.clone(),
        })
        .collect();
    versions.sort_by(|a, b| b.version.cmp(&a.version));
    versions
}

pub struct Earlier {
    release: InstalledComponent,
    source: Option<String>,
    permissions: Option<BTreeSet<StorePermission>>,
    connected: Connected,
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
            connected,
            release,
        }
    }

    pub fn is_agreed(
        &self,
        permissions: &BTreeSet<StorePermission>,
        connections: &BTreeSet<ComponentEdge>,
    ) -> bool {
        self.permissions.as_ref() == Some(permissions)
            && *connections == edges(&self.connected.connections)
    }

    pub fn blocked(&self) -> Option<String> {
        let unreadable = self.permissions.is_none().then(|| UNREADABLE.to_owned());
        unreadable.or_else(|| self.connected.unresolved())
    }

    pub async fn order(self, db: &Db, revision: i64) -> Result<Install> {
        let unreadable = || Error::invalid("plugin", UNREADABLE);
        let permissions = self.permissions.ok_or_else(unreadable)?;
        let row = self.release;
        let wanted = [ArtifactRef::new(row.plugin.clone(), row.digest.clone())];
        let stored = acloud_apps::blobs(&mut *db.connection().await?, &wanted).await?;
        let blob = stored.into_iter().next().ok_or(Error::NotFound)?;
        Ok(Install {
            plugin: row.plugin,
            version: row.version,
            digest: row.digest,
            authority: row.authority,
            manifest: row.manifest,
            imports: row.imports,
            exports: row.exports,
            source: self.source,
            permissions: permissions
                .into_iter()
                .map(|wanted| (wanted.capability, wanted.resource))
                .collect(),
            connections: edges(&self.connected.connections).into_iter().collect(),
            subscriptions: None,
            revision,
            migrations: Vec::new(),
            artwork: None,
            page: None,
            page_files: Vec::new(),
            code: Code::Stored(blob.blob_hash),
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
            version: "1.0.0".to_owned(),
            authority: String::new(),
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
