use acloud_api::{AdminAppVersionView, AdminAppView, StorePermission};
use acloud_core::Cloud;
use acloud_core::instance::InstanceChange;
use acloud_core::plugins::{
    ArtifactRef, ComponentEdge, ComponentError, DEFAULT_COMPONENT_SCOPE, InstalledComponent,
    InstalledPlugin,
};
use acloud_plugins::PluginManifest;
use axum::http::HeaderMap;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::validation::Valid;

use crate::http::handlers::admin_component_views as component_views;
use crate::http::handlers::admin_store_views::suite_apps;
use crate::http::handlers::store_install::{
    EdgeInput, PermissionInput, permission_set, same_edges,
};
use crate::http::{Failure, Result};
use crate::services::component_runtime::{AppInstall, Code, ComponentRuntime};
use crate::services::store::catalog::{self, App};
use crate::services::store::{events, offer, turned_off, views};
use crate::support::Account;

#[laravel::input]
#[validate(authenticated)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EnabledInput {
    enabled: bool,
}

#[laravel::input]
#[validate(authenticated)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VersionInput {
    #[validate(required)]
    digest: String,
    expected_revision: i64,
    permissions: Vec<PermissionInput>,
    connections: Vec<EdgeInput>,
    #[serde(default)]
    turn_on: bool,
}

pub async fn show(
    Params(id): Params<String>,
    headers: HeaderMap,
    cloud: Inject<Cloud>,
) -> Result<Page> {
    let found = catalog::load_for(&cloud, &headers).await?;
    let entry = found
        .apps
        .iter()
        .find(|app| app.id == id && (app.installed.is_some() || app.builtin.is_some()))
        .ok_or_else(|| Failure::from(laravel::abort(404)))?;
    let card = views::card(entry, &found.language);
    let record = match entry.builtin {
        Some(_) => None,
        None => Some(installed(&cloud, &id).await?),
    };
    let versions = versions(&cloud, &id, &found.language).await?;
    let subscriptions = events::installed(&cloud, &id, &found.language).await?;
    let refused = cloud
        .plugins
        .component_refusals(DEFAULT_COMPONENT_SCOPE)
        .await?;
    let mut permissions = views::described(permissions_of(entry, record.as_ref()), &found.language);
    turned_off::mark(&refused, &id, &mut permissions);
    let turned_off =
        turned_off::listed(&cloud, &id, &permissions, &subscriptions, &versions).await?;
    let app = AdminAppView {
        is_enabled: !card.is_off,
        installed_version: record
            .as_ref()
            .map_or_else(|| card.version.clone(), |found| found.version.clone()),
        card,
        permissions,
        subscriptions,
        turned_off,
        versions,
        revision: cloud
            .plugins
            .component_revision(DEFAULT_COMPONENT_SCOPE)
            .await?,
    };
    Ok(inertia::render("admin/App", props! { app }))
}

fn permissions_of(entry: &App, record: Option<&InstalledPlugin>) -> Vec<StorePermission> {
    match record.and_then(catalog::manifest_of) {
        Some(manifest) => views::declared(&manifest).into_iter().collect(),
        None => views::app_permissions(entry),
    }
}

async fn installed(cloud: &Cloud, id: &str) -> Result<InstalledPlugin> {
    cloud
        .plugins
        .get_plugin(id)
        .await?
        .ok_or_else(|| Failure::from(laravel::abort(404)))
}

async fn versions(cloud: &Cloud, id: &str, language: &str) -> Result<Vec<AdminAppVersionView>> {
    let current = current_members(cloud).await?;
    let rows = cloud.plugins.component_inventory().await?;
    let mut versions = Vec::new();
    for row in rows.into_iter().filter(|row| row.plugin == id) {
        let connected = connected(cloud, &row).await?;
        versions.push(AdminAppVersionView {
            is_current: current
                .iter()
                .any(|member| member.plugin == row.plugin && member.digest == row.digest),
            permissions: views::described(declared_by(&row), language),
            connections: connected.connections,
            digest: row.digest,
            version: row.version,
        });
    }
    versions.sort_by(|a, b| b.version.cmp(&a.version));
    Ok(versions)
}

async fn connected(cloud: &Cloud, row: &InstalledComponent) -> Result<offer::Connected> {
    let wiring = offer::Wiring {
        plugin: &row.plugin,
        digest: &row.digest,
        imports: &row.imports,
        exports: &row.exports,
    };
    Ok(offer::connect(cloud, &wiring).await?)
}

async fn current_members(cloud: &Cloud) -> Result<Vec<ArtifactRef>> {
    Ok(cloud
        .plugins
        .active_component_generation(DEFAULT_COMPONENT_SCOPE)
        .await?
        .map(|active| active.graph.order)
        .unwrap_or_default())
}

fn declared_by(row: &InstalledComponent) -> Vec<StorePermission> {
    serde_json::from_value::<PluginManifest>(row.manifest.clone())
        .map(|manifest| views::declared(&manifest).into_iter().collect())
        .unwrap_or_default()
}

pub async fn set_enabled(
    Authenticated(operator): Authenticated<Account>,
    Params(id): Params<String>,
    cloud: Inject<Cloud>,
    Valid(input): Valid<EnabledInput>,
) -> Result<Redirect> {
    if suite_apps().any(|suite| suite.id == id) {
        set_suite_app(&cloud, operator.user.id, &id, input.enabled).await?;
    } else if input.enabled {
        cloud
            .plugins
            .turn_component_on(&id, Some(operator.user.id))
            .await
            .map_err(|error| component_views::runtime_failure(error.into()))?;
    } else {
        cloud
            .plugins
            .set_component_desired_enabled(&id, false, Some(operator.user.id))
            .await?;
    }
    Ok(Redirect::back())
}

pub async fn remove(
    Authenticated(operator): Authenticated<Account>,
    Params(id): Params<String>,
    cloud: Inject<Cloud>,
) -> Result<Redirect> {
    cloud
        .plugins
        .uninstall_component(&id, Some(operator.user.id))
        .await
        .map_err(|error| match error {
            ComponentError::Core(acloud_core::Error::Invalid { reason, .. }) => {
                Failure::from(laravel::abort_with(409, reason))
            }
            ComponentError::Core(error) => error.into(),
            other => component_views::runtime_failure(other.into()),
        })?;
    Ok(Redirect::to("/store?section=installed"))
}

async fn set_suite_app(cloud: &Cloud, actor: i64, id: &str, is_enabled: bool) -> Result<()> {
    let current = cloud.instance.read().await?;
    let mut disabled = current.disabled_apps;
    disabled.retain(|entry| entry != id);
    if !is_enabled {
        disabled.push(id.to_owned());
    }
    let change = InstanceChange {
        name: current.name,
        language: current.language,
        start_page: current.start_page,
        disabled_apps: disabled,
        links_enabled: current.links_enabled,
        link_expiry_days: current.link_expiry_days,
        link_password_required: current.link_password_required,
    };
    cloud.instance.update(actor, &change).await?;
    Ok(())
}

pub(crate) async fn set_version(
    Authenticated(operator): Authenticated<Account>,
    Params(id): Params<String>,
    cloud: Inject<Cloud>,
    runtime: Inject<ComponentRuntime>,
    Valid(input): Valid<VersionInput>,
) -> Result<Redirect> {
    let record = installed(&cloud, &id).await?;
    let row = cloud
        .plugins
        .component_inventory()
        .await?
        .into_iter()
        .find(|row| row.plugin == id && row.digest == input.digest)
        .ok_or_else(|| Failure::from(laravel::abort(404)))?;
    let connected = connected(&cloud, &row).await?;
    let is_confirmed = permission_set(&input.permissions)
        == declared_by(&row).into_iter().collect()
        && same_edges(&input.connections, &connected.connections);
    if !is_confirmed {
        return Err(Failure::from(laravel::abort_with(
            409,
            "confirm what this version may do and use",
        )));
    }
    let mut request = earlier(
        &cloud,
        &record,
        row,
        connected,
        operator.user.id,
        input.expected_revision,
    )
    .await?;
    request.turn_on = input.turn_on;
    runtime
        .flight()
        .await
        .map_err(component_views::runtime_failure)?
        .install(request)
        .await
        .map_err(component_views::runtime_failure)?;
    Ok(Redirect::back())
}

async fn earlier(
    cloud: &Cloud,
    record: &InstalledPlugin,
    row: InstalledComponent,
    connected: offer::Connected,
    actor: i64,
    expected_revision: i64,
) -> Result<AppInstall> {
    if let Some(missing) = connected.unresolved() {
        return Err(Failure::invalid("plugin", missing));
    }
    let blob = cloud
        .plugins
        .component_blobs(&[ArtifactRef::new(row.plugin.clone(), row.digest.clone())])
        .await?
        .into_iter()
        .next()
        .ok_or_else(|| Failure::from(laravel::abort(404)))?;
    Ok(AppInstall {
        capabilities: declared_by(&row)
            .into_iter()
            .map(|wanted| (wanted.capability, wanted.resource))
            .collect(),
        connections: connected
            .connections
            .into_iter()
            .map(|view| ComponentEdge {
                consumer: view.edge.consumer,
                consumer_digest: view.edge.consumer_digest,
                interface: view.edge.interface,
                provider: view.edge.provider,
                provider_digest: view.edge.provider_digest,
            })
            .collect(),
        plugin: row.plugin,
        version: row.version,
        digest: row.digest,
        authority: row.authority,
        manifest: row.manifest,
        imports: row.imports,
        exports: row.exports,
        registry_id: record.source_registry_id.clone(),
        actor,
        artwork: None,
        page: None,
        subscriptions: None,
        expected_revision,
        turn_on: false,
        migrations: Vec::new(),
        code: Code::Stored(blob.blob_hash),
    })
}
