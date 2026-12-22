use std::collections::BTreeMap;

use acloud_api::{PluginCatalogItemView, PluginDetailView, PluginTestConnectionResponse};
use acloud_core::Cloud;
use acloud_core::plugins::{ComponentError, PluginRegistry};
use acloud_plugins::{InstallOptions, PluginError, PluginManager, RegistryPackageEntry};
use axum::Extension;
use axum::body::Bytes;
use laravel::http::HeaderMap;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::validation::Valid;
use serde_json::{Value, json};

use crate::http::handlers::admin_component_views as component_views;
use crate::http::handlers::admin_store_registry::cached_packages;
use crate::http::handlers::admin_store_settings::{save_settings, set_suite_app};
use crate::http::handlers::admin_store_views::{
    build_detail_view, build_store_view, builtin_views, installed_view,
};
use crate::http::handlers::{admin_component_engine, admin_store_components};
use crate::http::middleware::zone::ResolvedZone;
use crate::http::{Failure, Result};
use crate::services::component_runtime::ComponentRuntime;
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
    pub(super) scope_kind: Option<String>,
    #[serde(default)]
    pub(super) scope_id: Option<String>,
    #[serde(default)]
    pub(super) values: BTreeMap<String, String>,
    #[serde(default)]
    pub(super) clear_secrets: Vec<String>,
    #[serde(default)]
    pub(super) min_zone_id: Option<String>,
    #[serde(default)]
    pub(super) outside_ui: Option<String>,
    #[serde(default)]
    pub(super) mask_metadata: Option<bool>,
}

pub(super) fn map_plugin_error(error: PluginError) -> Failure {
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

pub(crate) async fn index(
    Authenticated(_account): Authenticated<Account>,
    Query(query): Query<admin_component_engine::StoreQuery>,
    cloud: Inject<Cloud>,
    runtime: Inject<ComponentRuntime>,
    Extension(resolved): Extension<ResolvedZone>,
) -> Result<Page> {
    let store = build_store_view(&cloud, &resolved.snapshot, &resolved.trust).await?;
    let engine = admin_component_engine::build(&cloud, &runtime, query.select.as_deref()).await?;
    Ok(inertia::render("admin/Store", props! { store, engine }))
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
    let component_authority = admin_store_components::install_authority(
        &cloud,
        reg,
        &entry,
        input.min_zone_id.is_some() || !input.granted_scopes.is_empty(),
    )
    .await?;
    let bytes = manager
        .registry()
        .download_package(&entry.download_url)
        .await
        .map_err(map_plugin_error)?;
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
        .map_err(admin_store_components::failure)?;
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
                keep_off: false,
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
                keep_off: false,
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
        set_suite_app(&cloud, account.user.id, &id, input.enabled).await?;
        let disabled = cloud.instance.read().await?.disabled_apps;
        let view = builtin_views(&disabled, &resolved.snapshot)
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
    save_settings(&cloud, &record, input).await?;
    let snapshot = cloud.access.snapshot().await?;
    let detail = build_detail_view(&cloud, &snapshot, &record).await?;
    Ok(Json(detail))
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
    Authenticated(account): Authenticated<Account>,
    Params(id): Params<String>,
    cloud: Inject<Cloud>,
    manager: Inject<PluginManager>,
) -> Result<Json<Value>> {
    let record = cloud.plugins.get_plugin(&id).await?;
    let is_switched_off_component =
        record.is_some_and(|record| record.runtime == "component" && !record.enabled);
    let deleted = if is_switched_off_component {
        cloud
            .plugins
            .uninstall_component(&id, Some(account.user.id))
            .await
            .map_err(|error| match error {
                ComponentError::Core(error) => removal_failure(error),
                other => component_views::runtime_failure(other.into()),
            })?;
        true
    } else {
        cloud
            .plugins
            .delete_plugin(&id)
            .await
            .map_err(removal_failure)?
    };
    let _ = manager.reload_plugin(&id).await;
    Ok(Json(json!({ "ok": deleted })))
}

fn removal_failure(error: acloud_core::Error) -> Failure {
    match error {
        acloud_core::Error::Invalid {
            field: "plugin",
            reason,
        } => Failure::from(laravel::abort_with(409, reason)),
        other => other.into(),
    }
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
        let found = cached_packages(reg)
            .into_iter()
            .find(|entry| entry.id == plugin_id);
        if let Some(found) = found {
            return Some((reg, found));
        }
    }
    None
}
