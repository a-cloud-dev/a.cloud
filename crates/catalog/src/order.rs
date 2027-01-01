use acloud_apps::{Code, Install, InstalledComponent};
use acloud_base::{Error, Result as Checked};
use acloud_files::blobs::Blobs;

use super::admission::PackageError;
use super::agreed::Agreed;
use super::choice::Offered;
use super::package::Package;
use super::stored::examined;
use super::sync;

pub fn order(offered: &Offered, package: Package, agreed: Agreed) -> Result<Install, PackageError> {
    let Package {
        manifest,
        component,
    } = package;
    let (imports, exports) = component.interfaces.map_err(PackageError::Refused)?;
    let artwork = component.artwork.into_iter().map(|(file, bytes)| {
        let hash = blake3::hash(&bytes).to_hex().to_string();
        (sync::row(&manifest.id, &file, hash), bytes)
    });
    Ok(Install {
        artwork: Some(artwork.collect()),
        manifest: serde_json::to_value(&manifest)
            .map_err(|error| PackageError::Refused(error.to_string()))?,
        plugin: manifest.id,
        version: manifest.version,
        is_in_development: false,
        digest: component.digest,
        authority: component.authority,
        author: component.author,
        imports,
        exports,
        source: Some(offered.registry.id.clone()),
        permissions: agreed
            .permissions
            .into_iter()
            .map(|wanted| (wanted.capability, wanted.resource))
            .collect(),
        connections: agreed.connections,
        subscriptions: Some(agreed.subscriptions),
        revision: agreed.revision,
        migrations: component.migrations,
        page: component.page,
        page_files: component.page_files,
        package_files: component.package_files,
        code: Code::New(component.code),
    })
}

pub(crate) async fn again(
    blobs: &Blobs,
    row: InstalledComponent,
    source: Option<String>,
    agreed: Agreed,
) -> Checked<Install> {
    if let Some(fault) = examined(blobs, &row.blob_hash).await? {
        return Err(Error::invalid("plugin", fault.reason()));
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
        source,
        permissions: agreed
            .permissions
            .into_iter()
            .map(|wanted| (wanted.capability, wanted.resource))
            .collect(),
        connections: agreed.connections,
        subscriptions: Some(agreed.subscriptions),
        revision: agreed.revision,
        migrations: Vec::new(),
        artwork: None,
        page: None,
        page_files: Vec::new(),
        package_files: Vec::new(),
        code: Code::Stored(row.blob_hash),
    })
}
