use acloud_api::{PluginRegistryView, PluginStoreView};
use acloud_core::Cloud;
use acloud_core::plugins::{self, PluginRegistry};
use acloud_plugins::{
    PluginError, RegistryClient, RegistryIndex, RegistryPackageEntry, require_public_key,
};
use laravel::prelude::*;
use laravel::validation::ValidRequest;
use serde_json::json;

use crate::http::{Failure, Result};
use crate::services::store::sync::{self, SyncError};
use crate::support::Account;
use crate::support::by::Operator;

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
        other => Failure::invalid("registry", other.to_string()),
    }
}

fn require_registry_key(key: &str) -> Result<()> {
    require_public_key(key).map_err(|_| Failure::invalid("publicKeyEd25519", "invalid"))
}

pub async fn add_registry(
    Authenticated(account): Authenticated<Account>,
    cloud: Inject<Cloud>,
    client: Inject<RegistryClient>,
    input: ValidRequest<RegistryInput>,
) -> Result<Redirect> {
    let (input, arrived) = input.into_parts();
    let operator = Operator::arrived(&account, &arrived);
    let by = operator.by(&cloud);
    let id = slugify(&input.name);
    let pub_key = input
        .public_key_ed25519
        .as_deref()
        .unwrap_or_default()
        .trim()
        .to_owned();
    require_registry_key(&pub_key)?;
    let created = cloud
        .plugins
        .registries
        .upsert(
            &PluginRegistry {
                id,
                name: input.name.trim().to_owned(),
                url: input.url.trim().to_owned(),
                public_key_ed25519: pub_key,
                enabled: true,
                etag: String::new(),
                cached_index_json: json!({}),
                synced_at: None,
                sync_error: String::new(),
            },
            &by,
        )
        .await?;
    let _ = sync::sync(&cloud, &client, &created, &by).await;
    Ok(Redirect::back())
}

pub async fn sync_registry(
    Authenticated(account): Authenticated<Account>,
    Params(id): Params<String>,
    cloud: Inject<Cloud>,
    client: Inject<RegistryClient>,
    arrived: Request,
) -> Result<Redirect> {
    let operator = Operator::arrived(&account, &arrived);
    let reg = plugins::registries::list(&mut *cloud.connection().await?)
        .await?
        .into_iter()
        .find(|row| row.id == id)
        .ok_or_else(|| Failure::from(laravel::abort(404)))?;
    require_registry_key(&reg.public_key_ed25519)?;
    sync::sync(&cloud, &client, &reg, &operator.by(&cloud))
        .await
        .map_err(|error| match error {
            SyncError::Index(error) => map_error(error),
            SyncError::Core(error) => error.into(),
            other => Failure::invalid("registry", other.to_string()),
        })?;
    Ok(Redirect::back())
}

pub(crate) async fn store_view(cloud: &Cloud) -> Result<PluginStoreView> {
    let registries = plugins::registries::list(&mut *cloud.connection().await?).await?;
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
