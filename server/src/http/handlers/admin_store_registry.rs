use std::collections::BTreeMap;

use acloud_api::{
    PluginCatalogItemView, PluginRegistryView, PluginRuntime, PluginStatus, PluginStoreView,
};
use acloud_core::Cloud;
use acloud_core::plugins::PluginRegistry;
use acloud_plugins::{
    FetchIndexResult, PluginError, PluginManager, RegistryPackageEntry, require_public_key,
};
use axum::Extension;
use laravel::http::{StatusCode, header};
use laravel::prelude::*;
use laravel::validation::Valid;
use serde_json::json;

use crate::http::handlers::admin_store_views::build_store_view;
use crate::http::middleware::zone::ResolvedZone;
use crate::http::{Failure, Result};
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
    manager: Inject<PluginManager>,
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
            cached_index_json: json!([]),
            synced_at: None,
        })
        .await?;
    if let Ok(FetchIndexResult::Updated { etag, entries }) = manager
        .registry()
        .fetch_index_if_changed(&url, &pub_key, None)
        .await
        && let Ok(value) = serde_json::to_value(&entries)
    {
        let _ = cloud
            .plugins
            .update_registry_cache(&id, &etag, &value)
            .await;
    }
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
    manager: Inject<PluginManager>,
    Extension(resolved): Extension<ResolvedZone>,
) -> Result<Json<PluginStoreView>> {
    let reg = cloud
        .plugins
        .list_registries()
        .await?
        .into_iter()
        .find(|row| row.id == id)
        .ok_or_else(|| Failure::from(laravel::abort(404)))?;
    require_registry_key(&reg.public_key_ed25519)?;
    let outcome = manager
        .registry()
        .fetch_index_if_changed(&reg.url, &reg.public_key_ed25519, Some(&reg.etag))
        .await
        .map_err(map_error)?;
    if let FetchIndexResult::Updated { etag, entries } = outcome {
        let value = serde_json::to_value(&entries)
            .map_err(|error| Failure::invalid("registry", error.to_string()))?;
        cloud
            .plugins
            .update_registry_cache(&reg.id, &etag, &value)
            .await?;
    }
    let store = build_store_view(&cloud, &resolved.snapshot, &resolved.trust).await?;
    Ok(Json(store))
}

pub async fn catalog_readme(
    Authenticated(_account): Authenticated<Account>,
    Params(id): Params<String>,
    cloud: Inject<Cloud>,
    manager: Inject<PluginManager>,
) -> Result<Response> {
    let registries = cloud.plugins.list_registries().await?;
    let readme_url = registries
        .iter()
        .filter_map(|reg| {
            serde_json::from_value::<Vec<RegistryPackageEntry>>(reg.cached_index_json.clone()).ok()
        })
        .flatten()
        .find(|entry| entry.id == id)
        .and_then(|entry| entry.readme_url)
        .ok_or_else(|| Failure::from(laravel::abort(404)))?;
    let markdown = manager
        .registry()
        .fetch_text(&readme_url)
        .await
        .map_err(map_error)?;
    Ok((
        StatusCode::OK,
        [(header::CONTENT_TYPE, "text/markdown; charset=utf-8")],
        markdown,
    )
        .into_response())
}

pub fn registry_view(row: &PluginRegistry) -> PluginRegistryView {
    let plugin_count = row
        .cached_index_json
        .as_array()
        .and_then(|arr| u32::try_from(arr.len()).ok())
        .unwrap_or(0);
    PluginRegistryView {
        id: row.id.clone(),
        name: row.name.clone(),
        url: row.url.clone(),
        public_key_ed25519: row.public_key_ed25519.clone(),
        enabled: row.enabled,
        synced_at: row.synced_at,
        plugin_count,
    }
}

fn is_local_page(url: &str) -> bool {
    url.starts_with('/')
        && !url.starts_with("//")
        && !url.contains(['\\', '%'])
        && !url.contains("..")
}

fn is_package_media(url: &str) -> bool {
    is_local_page(url) && (url.starts_with("/plugin-assets/") || url.starts_with("/suite-plugins/"))
}

pub fn catalog_from_registries(
    registries: &[PluginRegistry],
    installed_map: &BTreeMap<String, PluginCatalogItemView>,
) -> Vec<PluginCatalogItemView> {
    let mut catalog = Vec::new();
    for reg in registries {
        let Ok(entries) =
            serde_json::from_value::<Vec<RegistryPackageEntry>>(reg.cached_index_json.clone())
        else {
            continue;
        };
        for entry in entries {
            let existing = installed_map.get(&entry.id);
            let readme_url = entry
                .readme_url
                .as_ref()
                .map(|_| format!("/admin/store/catalog/{}/readme", entry.id));
            let icon_url = existing
                .and_then(|e| e.icon_url.clone())
                .or_else(|| entry.icon_url.filter(|u| is_package_media(u)));
            let screenshots = entry
                .screenshots
                .into_iter()
                .filter(|u| is_package_media(u))
                .collect();
            let video_url = entry.video_url.filter(|u| is_package_media(u));
            catalog.push(PluginCatalogItemView {
                id: entry.id,
                name: entry.name,
                version: entry.version.clone(),
                description: entry.description,
                category: entry.category,
                runtime: match entry.runtime.as_str() {
                    "http" => PluginRuntime::Http,
                    _ => PluginRuntime::Wasm,
                },
                icon_url,
                screenshots,
                video_url,
                readme_url,
                home_url: entry.home_url.filter(|u| is_local_page(u)),
                author: entry.author,
                registry_id: Some(reg.id.clone()),
                min_zone: entry.min_zone,
                depends_on: entry.depends_on,
                scopes: entry.scopes,
                http_hosts: entry.http_hosts,
                installed: existing.is_some(),
                enabled: existing.is_some_and(|e| e.enabled),
                installed_version: existing.map(|e| e.version.clone()),
                builtin: false,
                has_update: existing.is_some_and(|e| e.version != entry.version),
                status: existing.map_or(PluginStatus::Disabled, |e| e.status),
                last_error: existing.and_then(|e| e.last_error.clone()),
                config_fields: Vec::new(),
                slots: Vec::new(),
            });
        }
    }
    catalog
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
