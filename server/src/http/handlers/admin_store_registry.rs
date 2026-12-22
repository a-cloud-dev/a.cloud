use acloud_api::{PluginRegistryView, PluginStoreView};
use acloud_core::Cloud;
use acloud_core::plugins::PluginRegistry;
use acloud_plugins::{
    PluginError, RegistryClient, RegistryIndex, RegistryPackageEntry, require_public_key,
};
use laravel::prelude::*;
use laravel::validation::Valid;
use serde_json::json;

use crate::http::{Failure, Result};
use crate::services::store::sync::{self, SyncError};
use crate::support::Account;

#[laravel::input]
#[validate(authenticated)]
#[serde(rename_all = "camelCase")]
pub struct RegistryInput {
    #[validate(required.message("required"))]
    name: String,
    #[validate(required.message("required"))]
    url: String,
    #[serde(default)]
    public_key_ed25519: Option<String>,
}

fn map_error(error: PluginError) -> Failure {
    match error {
        PluginError::InvalidManifest(msg)
        | PluginError::InvalidPackage(msg)
        | PluginError::InvalidSignature(msg) => Failure::invalid("registry", msg),
        PluginError::NotFound(_) => Failure::from(laravel::abort(404)),
        PluginError::Core(err) => Failure::from(err),
        other => Failure::from(laravel::Error::new(502, other)),
    }
}

fn require_registry_key(key: &str) -> Result<()> {
    require_public_key(key).map_err(|_| {
        Failure::invalid(
            "publicKeyEd25519",
            "a registry needs its Ed25519 public key (64 hex characters) so that its packages can be verified",
        )
    })
}

pub async fn add_registry(
    Authenticated(_account): Authenticated<Account>,
    cloud: Inject<Cloud>,
    client: Inject<RegistryClient>,
    Valid(input): Valid<RegistryInput>,
) -> Result<Json<PluginRegistryView>> {
    let id = slugify(&input.name);
    let url = input.url.trim().to_owned();
    let pub_key = input
        .public_key_ed25519
        .as_deref()
        .unwrap_or_default()
        .trim()
        .to_owned();
    require_registry_key(&pub_key)?;
    let created = cloud
        .plugins
        .upsert_registry(&PluginRegistry {
            id: id.clone(),
            name: input.name.trim().to_owned(),
            url: url.clone(),
            public_key_ed25519: pub_key.clone(),
            enabled: true,
            etag: String::new(),
            cached_index_json: json!({}),
            synced_at: None,
            sync_error: String::new(),
        })
        .await?;
    let _ = sync::sync(&cloud, &client, &created).await;
    let fresh = cloud
        .plugins
        .list_registries()
        .await?
        .into_iter()
        .find(|row| row.id == id)
        .unwrap_or(created);
    Ok(Json(registry_view(&fresh)))
}

pub async fn sync_registry(
    Authenticated(_account): Authenticated<Account>,
    Params(id): Params<String>,
    cloud: Inject<Cloud>,
    client: Inject<RegistryClient>,
) -> Result<Json<PluginStoreView>> {
    let reg = cloud
        .plugins
        .list_registries()
        .await?
        .into_iter()
        .find(|row| row.id == id)
        .ok_or_else(|| Failure::from(laravel::abort(404)))?;
    require_registry_key(&reg.public_key_ed25519)?;
    sync::sync(&cloud, &client, &reg)
        .await
        .map_err(|error| match error {
            SyncError::Index(error) => map_error(error),
            SyncError::Core(error) => error.into(),
            other => Failure::invalid("registry", other.to_string()),
        })?;
    Ok(Json(store_view(&cloud).await?))
}

pub(crate) async fn store_view(cloud: &Cloud) -> Result<PluginStoreView> {
    let registries = cloud.plugins.list_registries().await?;
    Ok(PluginStoreView {
        registries: registries.iter().map(registry_view).collect(),
    })
}

fn registry_view(row: &PluginRegistry) -> PluginRegistryView {
    let plugin_count = u32::try_from(cached_packages(row).len()).unwrap_or(0);
    PluginRegistryView {
        id: row.id.clone(),
        name: row.name.clone(),
        url: row.url.clone(),
        public_key_ed25519: row.public_key_ed25519.clone(),
        enabled: row.enabled,
        synced_at: row.synced_at,
        plugin_count,
        sync_error: Some(row.sync_error.clone()).filter(|error| !error.is_empty()),
        needs_key: row.needs_key(),
    }
}

fn cached_packages(row: &PluginRegistry) -> Vec<RegistryPackageEntry> {
    if row.needs_key() {
        return Vec::new();
    }
    serde_json::from_value::<RegistryIndex>(row.cached_index_json.clone())
        .map(|index| index.packages)
        .unwrap_or_default()
}

fn slugify(raw: &str) -> String {
    let slug: String = raw
        .trim()
        .to_ascii_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    let trimmed = slug.trim_matches('-');
    if trimmed.is_empty() {
        "registry".to_owned()
    } else {
        trimmed.chars().take(48).collect()
    }
}
