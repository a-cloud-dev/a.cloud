use std::collections::BTreeMap;

use acloud_api::{PluginCatalogItemView, PluginDetailView, PluginTestConnectionResponse};
use acloud_core::Cloud;
use acloud_core::access::{ExposurePolicy, OutsideUi, TargetKind};
use acloud_core::instance::InstanceChange;
use acloud_core::plugins::PluginRegistry;
use acloud_plugins::{
    InstallOptions, PluginError, PluginManager, PluginManifest, RegistryPackageEntry,
};
use axum::Extension;
use axum::body::Bytes;
use laravel::http::HeaderMap;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::validation::Valid;
use serde_json::{Value, json};

use crate::http::handlers::admin_store_views::{
    build_detail_view, build_store_view, builtin_views, installed_view,
};
use crate::http::middleware::zone::ResolvedZone;
use crate::http::{Failure, Result};
use crate::identity::vault;
use crate::support::Account;

#[laravel::input]
#[validate(authenticated)]
#[serde(rename_all = "camelCase")]
pub struct InstallInput {
    #[serde(default)]
    registry_id: Option<String>,
    #[serde(default)]
    min_zone_id: Option<String>,
    #[serde(default)]
    granted_scopes: Vec<String>,
}

#[laravel::input]
#[validate(authenticated)]
#[serde(rename_all = "camelCase")]
pub struct ToggleInput {
    enabled: bool,
}

#[laravel::input]
#[validate(authenticated)]
#[serde(rename_all = "camelCase")]
pub struct ConfigInput {
    #[serde(default)]
    scope_kind: Option<String>,
    #[serde(default)]
    scope_id: Option<String>,
    #[serde(default)]
    values: BTreeMap<String, String>,
    #[serde(default)]
    clear_secrets: Vec<String>,
    #[serde(default)]
    min_zone_id: Option<String>,
    #[serde(default)]
    outside_ui: Option<String>,
    #[serde(default)]
    mask_metadata: Option<bool>,
}

fn map_plugin_error(error: PluginError) -> Failure {
    match error {
        PluginError::InvalidManifest(msg)
        | PluginError::InvalidPackage(msg)
        | PluginError::InvalidSignature(msg) => Failure::invalid("plugin", msg),
        PluginError::CapabilityDenied(msg) => Failure::from(laravel::abort_with(403, msg)),
        PluginError::NotFound(_) => Failure::from(laravel::abort(404)),
        PluginError::Core(err) => Failure::from(err),
        other => Failure::from(laravel::Error::new(500, other)),
    }
}

pub async fn index(
    Authenticated(_account): Authenticated<Account>,
    cloud: Inject<Cloud>,
    Extension(resolved): Extension<ResolvedZone>,
) -> Result<Page> {
    let store = build_store_view(&cloud, &resolved.snapshot, &resolved.trust).await?;
    Ok(inertia::render("admin/Store", props! { store }))
}

pub async fn show(
    Authenticated(_account): Authenticated<Account>,
    Params(id): Params<String>,
    cloud: Inject<Cloud>,
    Extension(resolved): Extension<ResolvedZone>,
) -> Result<Json<PluginDetailView>> {
    let record = cloud
        .plugins
        .get_plugin(&id)
        .await?
        .ok_or_else(|| Failure::from(laravel::abort(404)))?;
    let detail = build_detail_view(&cloud, &resolved.snapshot, &record).await?;
    Ok(Json(detail))
}

#[cfg(feature = "component-packages")]
async fn component_install_authority(
    cloud: &Cloud,
    registry: &PluginRegistry,
    entry: &RegistryPackageEntry,
    input: &InstallInput,
) -> Result<Option<crate::services::component_packages::TrustedAuthority>> {
    if entry.runtime != "component" {
        return Ok(None);
    }
    if input.min_zone_id.is_some() || !input.granted_scopes.is_empty() {
        return Err(Failure::invalid(
            "plugin",
            "component installation does not grant capabilities or change zones",
        ));
    }
    crate::services::component_packages::trusted_authority(cloud, registry)
        .await
        .map(Some)
        .map_err(map_plugin_error)
}

pub async fn install(
    Authenticated(account): Authenticated<Account>,
    Params(id): Params<String>,
    cloud: Inject<Cloud>,
    manager: Inject<PluginManager>,
    Valid(input): Valid<InstallInput>,
) -> Result<Json<PluginCatalogItemView>> {
    let registries = cloud.plugins.list_registries().await?;
    let (reg, entry) = find_registry_entry(&registries, &id, input.registry_id.as_deref())
        .ok_or_else(|| Failure::from(laravel::abort(404)))?;
    #[cfg(feature = "component-packages")]
    let component_authority = component_install_authority(&cloud, reg, &entry, &input).await?;
    let bytes = manager
        .registry()
        .download_package(&entry.download_url)
        .await
        .map_err(map_plugin_error)?;
    #[cfg(feature = "component-packages")]
    if let Some(authority) = component_authority {
        let record = crate::services::component_packages::stage_registry_package(
            &cloud,
            reg,
            &entry,
            &authority,
            account.user.id,
            &bytes,
        )
        .await
        .map_err(map_plugin_error)?;
        return Ok(Json(installed_view(&record, &[])));
    }
    let signature = (!reg.public_key_ed25519.trim().is_empty()).then(|| {
        (
            reg.public_key_ed25519.clone(),
            entry.signature_ed25519.clone(),
        )
    });
    let scopes = (!input.granted_scopes.is_empty()).then_some(input.granted_scopes);
    let record = manager
        .install_acpkg(
            &bytes,
            InstallOptions {
                expected_sha256: Some(entry.sha256.clone()),
                signature,
                source_registry_id: Some(reg.id.clone()),
                installed_by: Some(account.user.id),
                granted_scopes: scopes,
                min_zone_override: input.min_zone_id,
            },
        )
        .await
        .map_err(map_plugin_error)?;
    Ok(Json(installed_view(&record, &[])))
}

pub async fn upload(
    Authenticated(account): Authenticated<Account>,
    manager: Inject<PluginManager>,
    headers: HeaderMap,
    bytes: Bytes,
) -> Result<Json<PluginCatalogItemView>> {
    let header_str = |name: &str| {
        headers
            .get(name)
            .and_then(|v| v.to_str().ok())
            .map(str::trim)
            .filter(|v| !v.is_empty())
            .map(str::to_owned)
    };
    let pub_key = header_str("x-acloud-public-key");
    let sig = header_str("x-acloud-signature");
    let expected_sha = header_str("x-acloud-sha256");
    let min_zone = header_str("x-acloud-min-zone");
    let signature = match (pub_key, sig) {
        (Some(k), Some(s)) => Some((k, s)),
        (Some(_), None) | (None, Some(_)) => {
            return Err(Failure::invalid(
                "signature",
                "both x-acloud-public-key and x-acloud-signature headers are required",
            ));
        }
        (None, None) => None,
    };
    let record = manager
        .install_acpkg(
            &bytes,
            InstallOptions {
                expected_sha256: expected_sha,
                signature,
                source_registry_id: None,
                installed_by: Some(account.user.id),
                granted_scopes: None,
                min_zone_override: min_zone,
            },
        )
        .await
        .map_err(map_plugin_error)?;
    Ok(Json(installed_view(&record, &[])))
}

pub async fn toggle(
    Authenticated(account): Authenticated<Account>,
    Params(id): Params<String>,
    cloud: Inject<Cloud>,
    manager: Inject<PluginManager>,
    Extension(resolved): Extension<ResolvedZone>,
    Valid(input): Valid<ToggleInput>,
) -> Result<Json<PluginCatalogItemView>> {
    if matches!(id.as_str(), "wiki" | "projects") {
        let current = cloud.instance.read().await?;
        let mut disabled = current.disabled_apps;
        disabled.retain(|entry| entry != &id);
        if !input.enabled {
            disabled.push(id.clone());
        }
        let updated = cloud
            .instance
            .update(
                account.user.id,
                &InstanceChange {
                    name: current.name,
                    language: current.language,
                    start_page: current.start_page,
                    disabled_apps: disabled,
                    links_enabled: current.links_enabled,
                    link_expiry_days: current.link_expiry_days,
                    link_password_required: current.link_password_required,
                },
            )
            .await?;
        let view = builtin_views(&updated.disabled_apps, &resolved.snapshot)
            .into_iter()
            .find(|item| item.id == id)
            .ok_or_else(|| Failure::from(laravel::abort(404)))?;
        return Ok(Json(view));
    }
    let record = cloud.plugins.set_enabled(&id, input.enabled).await?;
    let _ = manager.reload_plugin(&id).await;
    let cfgs = cloud.plugins.list_configs(&id, "instance", "").await?;
    let keys: Vec<String> = cfgs.into_iter().map(|c| c.key).collect();
    Ok(Json(installed_view(&record, &keys)))
}

pub async fn update_config(
    Authenticated(_account): Authenticated<Account>,
    Params(id): Params<String>,
    cloud: Inject<Cloud>,
    Valid(input): Valid<ConfigInput>,
) -> Result<Json<PluginDetailView>> {
    let record = cloud
        .plugins
        .get_plugin(&id)
        .await?
        .ok_or_else(|| Failure::from(laravel::abort(404)))?;
    let manifest: PluginManifest = serde_json::from_value(record.manifest_json.clone())
        .map_err(|error| Failure::invalid("manifest", error.to_string()))?;
    let mut entries = Vec::new();
    for (key, value) in input.values {
        let is_secret = manifest
            .config
            .instance
            .get(&key)
            .is_some_and(|spec| spec.field_type == "secret");
        let stored = if is_secret {
            vault::seal(&value)?
        } else {
            value
        };
        entries.push((key, stored, is_secret));
    }
    let scope_kind = input.scope_kind.as_deref().unwrap_or("instance");
    let scope_id = input.scope_id.as_deref().unwrap_or_default();
    cloud
        .plugins
        .save_configs(&id, scope_kind, scope_id, &entries, &input.clear_secrets)
        .await?;
    if let Some(min_zone_id) = input.min_zone_id {
        update_plugin_zone(
            &cloud,
            &id,
            min_zone_id,
            input.outside_ui,
            input.mask_metadata,
        )
        .await?;
    }
    let snapshot = cloud.access.snapshot().await?;
    let detail = build_detail_view(&cloud, &snapshot, &record).await?;
    Ok(Json(detail))
}

async fn update_plugin_zone(
    cloud: &Cloud,
    plugin_id: &str,
    min_zone_id: String,
    outside_ui: Option<String>,
    mask_metadata: Option<bool>,
) -> Result<()> {
    let snapshot = cloud.access.snapshot().await?;
    let mut policies: Vec<ExposurePolicy> = snapshot.policies.values().cloned().collect();
    let existing = snapshot
        .policies
        .get(&(TargetKind::Plugin, plugin_id.to_owned()))
        .cloned();
    policies.retain(|p| !(p.target_kind == TargetKind::Plugin && p.target_id == plugin_id));
    policies.push(ExposurePolicy {
        target_kind: TargetKind::Plugin,
        target_id: plugin_id.to_owned(),
        min_zone_id,
        outside_ui: outside_ui
            .as_deref()
            .and_then(OutsideUi::parse)
            .unwrap_or_else(|| existing.as_ref().map_or(OutsideUi::Lock, |p| p.outside_ui)),
        mask_metadata: mask_metadata
            .unwrap_or_else(|| existing.as_ref().is_some_and(|p| p.mask_metadata)),
        allow_cross_zone_write_only: existing
            .as_ref()
            .is_some_and(|p| p.allow_cross_zone_write_only),
    });
    cloud.access.save_policies(&policies).await?;
    Ok(())
}

pub async fn test(
    Authenticated(_account): Authenticated<Account>,
    Params(id): Params<String>,
    manager: Inject<PluginManager>,
    cloud: Inject<Cloud>,
) -> Result<Json<PluginTestConnectionResponse>> {
    let started = std::time::Instant::now();
    let mut outcome = manager
        .test_connection(&id)
        .await
        .map_err(map_plugin_error)?;
    if id == "tex" && outcome.ok && super::tex_compile::enabled(&cloud).await? {
        let available = super::tex_compile::available(&cloud).await?;
        outcome.ok = available;
        outcome.latency_ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(0);
        outcome.message = if available {
            "TeX compiler worker is available".to_owned()
        } else {
            "TeX compiler worker is unavailable".to_owned()
        };
    }
    Ok(Json(outcome))
}

pub async fn destroy(
    Authenticated(_account): Authenticated<Account>,
    Params(id): Params<String>,
    cloud: Inject<Cloud>,
    manager: Inject<PluginManager>,
) -> Result<Json<Value>> {
    let deleted = cloud.plugins.delete_plugin(&id).await?;
    let _ = manager.reload_plugin(&id).await;
    Ok(Json(json!({ "ok": deleted })))
}

fn find_registry_entry<'a>(
    registries: &'a [PluginRegistry],
    plugin_id: &str,
    preferred: Option<&str>,
) -> Option<(&'a PluginRegistry, RegistryPackageEntry)> {
    for reg in registries {
        if preferred.is_some_and(|want| want != reg.id) {
            continue;
        }
        if let Ok(entries) =
            serde_json::from_value::<Vec<RegistryPackageEntry>>(reg.cached_index_json.clone())
            && let Some(found) = entries.into_iter().find(|entry| entry.id == plugin_id)
        {
            return Some((reg, found));
        }
    }
    None
}
