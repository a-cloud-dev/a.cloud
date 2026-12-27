use acloud_api::StorePermission;
use acloud_apps::{
    ComponentEdge, ComponentImport, ComponentPage, ComponentSubscription, PluginArtwork,
};
use acloud_store::Migration;
use bytes::Bytes;
use serde_json::Value;

use super::admission::PackageError;
use super::agreed::Agreed;
use super::catalog::Offered;
use super::package::Package;
use super::sync;

pub struct Order {
    pub plugin: String,
    pub version: String,
    pub digest: String,
    pub authority: String,
    pub manifest: Value,
    pub imports: Vec<ComponentImport>,
    pub exports: Vec<String>,
    pub source: Option<String>,
    pub permissions: Vec<StorePermission>,
    pub connections: Vec<ComponentEdge>,
    pub subscriptions: Option<Vec<ComponentSubscription>>,
    pub revision: i64,
    pub migrations: Vec<Migration>,
    pub artwork: Option<Vec<(PluginArtwork, Bytes)>>,
    pub page: Option<ComponentPage>,
    pub page_files: Vec<Bytes>,
    pub code: OrderedCode,
}

pub enum OrderedCode {
    Stored(String),
    New(Bytes),
}

pub fn order(offered: &Offered, package: Package, agreed: Agreed) -> Result<Order, PackageError> {
    let Package {
        manifest,
        component,
    } = package;
    let (imports, exports) = component.interfaces.map_err(PackageError::Refused)?;
    let artwork = component.artwork.into_iter().map(|(file, bytes)| {
        let hash = blake3::hash(&bytes).to_hex().to_string();
        (sync::row(&manifest.id, &file, hash), bytes)
    });
    Ok(Order {
        artwork: Some(artwork.collect()),
        manifest: serde_json::to_value(&manifest)
            .map_err(|error| PackageError::Refused(error.to_string()))?,
        plugin: manifest.id,
        version: manifest.version,
        digest: component.digest,
        authority: component.authority,
        imports,
        exports,
        source: Some(offered.registry.id.clone()),
        permissions: agreed.permissions.into_iter().collect(),
        connections: agreed.connections,
        subscriptions: Some(agreed.subscriptions),
        revision: agreed.revision,
        migrations: component.migrations,
        page: component.page,
        page_files: component.page_files,
        code: OrderedCode::New(component.code),
    })
}
