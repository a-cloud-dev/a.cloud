use acloud_api::StorePermission;
use acloud_apps::{
    ComponentEdge, ComponentImport, ComponentPage, ComponentSubscription, PluginArtwork,
};
use acloud_store::Migration;
use bytes::Bytes;
use serde_json::Value;

use super::agreed::Agreed;
use super::catalog::Offered;
use super::package::Package;
use super::sync;
use crate::services::component_packages::StagingError;

pub(crate) struct Order {
    pub(crate) plugin: String,
    pub(crate) version: String,
    pub(crate) digest: String,
    pub(crate) authority: String,
    pub(crate) manifest: Value,
    pub(crate) imports: Vec<ComponentImport>,
    pub(crate) exports: Vec<String>,
    pub(crate) source: Option<String>,
    pub(crate) permissions: Vec<StorePermission>,
    pub(crate) connections: Vec<ComponentEdge>,
    pub(crate) subscriptions: Option<Vec<ComponentSubscription>>,
    pub(crate) revision: i64,
    pub(crate) migrations: Vec<Migration>,
    pub(crate) artwork: Option<Vec<(PluginArtwork, Bytes)>>,
    pub(crate) page: Option<ComponentPage>,
    pub(crate) page_files: Vec<Bytes>,
    pub(crate) code: OrderedCode,
}

pub(crate) enum OrderedCode {
    Stored(String),
    New(Bytes),
}

pub(crate) fn order(
    offered: &Offered,
    package: Package,
    agreed: Agreed,
) -> Result<Order, StagingError> {
    let Package {
        manifest,
        component,
    } = package;
    let (imports, exports) = component.interfaces.map_err(StagingError::Refused)?;
    let artwork = component.artwork.into_iter().map(|(file, bytes)| {
        let hash = blake3::hash(&bytes).to_hex().to_string();
        (sync::row(&manifest.id, &file, hash), bytes)
    });
    Ok(Order {
        artwork: Some(artwork.collect()),
        manifest: serde_json::to_value(&manifest)
            .map_err(|error| StagingError::Refused(error.to_string()))?,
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
