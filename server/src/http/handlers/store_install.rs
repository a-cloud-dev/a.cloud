use std::collections::BTreeSet;

use acloud_api::{StoreConnectionView, StoreOfferView, StorePermission};
use acloud_core::Cloud;
use acloud_core::plugins::{ComponentEdge, InstalledPlugin};
use acloud_plugins::{InstallOptions, PluginManager};
use axum::http::{HeaderMap, StatusCode};
use laravel::http::{IntoResponse, Response};
use laravel::prelude::*;
use laravel::validation::Valid;

use crate::http::handlers::admin_component_views as component_views;
use crate::http::handlers::admin_store::map_plugin_error;
use crate::http::handlers::admin_store_components;
use crate::http::{Failure, Result};
use crate::services::component_runtime::{AppInstall, Code, ComponentRuntime};
use crate::services::store::catalog::{self, Offered};
use crate::services::store::package::{self, Component, Package};
use crate::services::store::{offer, sync};
use crate::support::Account;

#[laravel::input]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PermissionInput {
    #[validate(required)]
    capability: String,
    #[serde(default)]
    resource: Option<String>,
}

#[laravel::input]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EdgeInput {
    #[validate(required)]
    consumer: String,
    #[validate(required)]
    consumer_digest: String,
    #[validate(required)]
    interface: String,
    #[validate(required)]
    provider: String,
    #[validate(required)]
    provider_digest: String,
    #[validate(required)]
    export: String,
    #[serde(default)]
    required: bool,
}

#[laravel::input]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChoiceInput {
    #[validate(required)]
    interface: String,
    #[validate(required)]
    provider: String,
}

#[laravel::input]
#[validate(authenticated)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct InstallAppInput {
    #[validate(required)]
    registry_id: String,
    #[validate(required)]
    sha256: String,
    expected_revision: i64,
    permissions: Vec<PermissionInput>,
    connections: Vec<EdgeInput>,
    #[serde(default)]
    choices: Vec<ChoiceInput>,
    #[serde(default)]
    turn_on: bool,
}

pub(super) fn permission_set(input: &[PermissionInput]) -> BTreeSet<StorePermission> {
    input
        .iter()
        .map(|wanted| StorePermission {
            capability: wanted.capability.clone(),
            resource: wanted.resource.clone(),
        })
        .collect()
}

pub(crate) async fn install(
    Authenticated(operator): Authenticated<Account>,
    Params(id): Params<String>,
    headers: HeaderMap,
    cloud: Inject<Cloud>,
    manager: Inject<PluginManager>,
    runtime: Inject<ComponentRuntime>,
    Valid(input): Valid<InstallAppInput>,
) -> Result<Response> {
    let found = catalog::load_for(&cloud, &headers).await?;
    let language = found.language;
    let app = found
        .apps
        .into_iter()
        .find(|app| app.id == id)
        .ok_or_else(|| Failure::from(laravel::abort(404)))?;
    let offered = app
        .offered
        .as_ref()
        .filter(|offered| {
            offered.registry.id == input.registry_id && offered.entry.sha256 == input.sha256
        })
        .ok_or_else(|| Failure::from(laravel::abort_with(409, "the offer has changed")))?;
    let package = package::fetch(&manager, &offered.registry, &offered.entry)
        .await
        .map_err(admin_store_components::failure)?;
    let installed = app.installed.as_ref();
    let mut current = offer::offer(&cloud, offered, &package, installed, &language).await?;
    if let Some(reason) = &current.blocked {
        return Err(Failure::invalid("plugin", reason.clone()));
    }
    let Some(picked) = chosen(&input, &current).filter(|_| confirms(&input, &current)) else {
        return Ok((StatusCode::CONFLICT, Json(current)).into_response());
    };
    current.connections.extend(picked);
    let is_off = app.installed.as_ref().is_some_and(|record| !record.enabled);
    let actor = operator.user.id;
    match package.component {
        Some(component) => {
            let mut request = app_install(offered, package.manifest, component, &current, actor)?;
            request.turn_on = input.turn_on;
            runtime
                .flight()
                .await
                .map_err(component_views::runtime_failure)?
                .install(request)
                .await
                .map_err(component_views::runtime_failure)?;
        }
        None => {
            let keep_off = is_off && !input.turn_on;
            install_classic(&manager, offered, &package, actor, keep_off).await?;
        }
    }
    Ok(Redirect::back().into_response())
}

fn confirms(input: &InstallAppInput, offer: &StoreOfferView) -> bool {
    let permissions: BTreeSet<StorePermission> = offer
        .permissions
        .iter()
        .map(|view| view.permission.clone())
        .collect();
    let shown: BTreeSet<_> = offer
        .connections
        .iter()
        .map(|view| {
            let edge = &view.edge;
            (
                &edge.consumer,
                &edge.consumer_digest,
                &edge.interface,
                &edge.provider,
                &edge.provider_digest,
            )
        })
        .collect();
    let confirmed: BTreeSet<_> = input
        .connections
        .iter()
        .map(|edge| {
            (
                &edge.consumer,
                &edge.consumer_digest,
                &edge.interface,
                &edge.provider,
                &edge.provider_digest,
            )
        })
        .collect();
    input.expected_revision == offer.revision
        && permission_set(&input.permissions) == permissions
        && confirmed == shown
}

fn chosen(input: &InstallAppInput, offer: &StoreOfferView) -> Option<Vec<StoreConnectionView>> {
    let mut picked = Vec::new();
    let mut answered = BTreeSet::new();
    for choice in &input.choices {
        let open = offer
            .choices
            .iter()
            .find(|open| open.interface == choice.interface)?;
        let found = open
            .candidates
            .iter()
            .find(|view| view.edge.provider == choice.provider)?;
        if !answered.insert(&choice.interface) {
            return None;
        }
        picked.push(found.clone());
    }
    offer
        .choices
        .iter()
        .all(|open| !open.required || answered.contains(&open.interface))
        .then_some(picked)
}

fn app_install(
    offered: &Offered,
    manifest: acloud_plugins::PluginManifest,
    component: Component,
    offer: &StoreOfferView,
    actor: i64,
) -> Result<AppInstall> {
    let (imports, exports) = component
        .interfaces
        .map_err(|reason| Failure::invalid("plugin", reason))?;
    let artwork = component
        .artwork
        .into_iter()
        .map(|(file, bytes)| {
            let hash = blake3::hash(&bytes).to_hex().to_string();
            (sync::row(&manifest.id, &file, hash), bytes)
        })
        .collect();
    Ok(AppInstall {
        plugin: manifest.id.clone(),
        version: manifest.version.clone(),
        digest: component.digest,
        authority: component.authority,
        manifest: serde_json::to_value(&manifest)
            .map_err(|error| Failure::invalid("manifest", error.to_string()))?,
        imports,
        exports,
        registry_id: Some(offered.registry.id.clone()),
        actor,
        capabilities: offer
            .permissions
            .iter()
            .map(|view| {
                let wanted = view.permission.clone();
                (wanted.capability, wanted.resource)
            })
            .collect(),
        connections: offer
            .connections
            .iter()
            .map(|view| ComponentEdge {
                consumer: view.edge.consumer.clone(),
                consumer_digest: view.edge.consumer_digest.clone(),
                interface: view.edge.interface.clone(),
                provider: view.edge.provider.clone(),
                provider_digest: view.edge.provider_digest.clone(),
            })
            .collect(),
        artwork: Some(artwork),
        expected_revision: offer.revision,
        turn_on: true,
        code: Code::New(component.code),
    })
}

async fn install_classic(
    manager: &PluginManager,
    offered: &Offered,
    package: &Package,
    actor: i64,
    keep_off: bool,
) -> Result<InstalledPlugin> {
    let key = offered.registry.public_key_ed25519.clone();
    manager
        .install_acpkg(
            &package.bytes,
            InstallOptions {
                expected_sha256: Some(offered.entry.sha256.clone()),
                signature: Some((key, offered.entry.signature_ed25519.clone())),
                source_registry_id: Some(offered.registry.id.clone()),
                installed_by: Some(actor),
                granted_scopes: Some(package.manifest.capabilities.scopes.clone()),
                min_zone_override: None,
                keep_off,
            },
        )
        .await
        .map_err(map_plugin_error)
}
