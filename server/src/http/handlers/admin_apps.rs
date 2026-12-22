use std::collections::BTreeMap;

use acloud_api::{AdminAppVersionView, AdminAppView, StorePermission};
use acloud_core::Cloud;
use acloud_core::access::{TargetKind, ZoneSnapshot};
use acloud_core::plugins::{
    ArtifactRef, ComponentEdge, DEFAULT_COMPONENT_SCOPE, InstalledComponent, InstalledPlugin,
};
use acloud_plugins::{PluginManager, PluginManifest};
use axum::Extension;
use axum::http::HeaderMap;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::validation::Valid;

use crate::http::handlers::admin_component_views as component_views;
use crate::http::handlers::admin_store::{ConfigInput, map_plugin_error};
use crate::http::handlers::admin_store_settings::{save_settings, set_suite_app};
use crate::http::handlers::admin_store_views::{build_detail_view, suite_apps};
use crate::http::handlers::store::open_links;
use crate::http::handlers::store_install::{PermissionInput, permission_set};
use crate::http::middleware::zone::ResolvedZone;
use crate::http::{Failure, Result};
use crate::services::component_runtime::{AppInstall, Code, ComponentRuntime};
use crate::services::store::{catalog, offer, views};
use crate::support::Account;

const COMPONENT: &str = "component";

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
    #[serde(default)]
    turn_on: bool,
}

pub async fn show(
    Params(id): Params<String>,
    headers: HeaderMap,
    cloud: Inject<Cloud>,
    manager: Inject<PluginManager>,
    Extension(resolved): Extension<ResolvedZone>,
) -> Result<Page> {
    let found = catalog::load_for(&cloud, &headers).await?;
    let entry = found
        .apps
        .iter()
        .find(|app| app.id == id && (app.installed.is_some() || app.builtin.is_some()))
        .ok_or_else(|| Failure::from(laravel::abort(404)))?;
    let card = views::card(entry, &found.language, &open_links(&manager));
    let record = match entry.builtin {
        Some(_) => None,
        None => Some(installed(&cloud, &id).await?),
    };
    let versions = versions(&cloud, &id, &found.language).await?;
    let mut app = AdminAppView {
        is_enabled: !card.is_off,
        installed_version: record
            .as_ref()
            .map_or_else(|| card.version.clone(), |found| found.version.clone()),
        card,
        settings: Vec::new(),
        values: BTreeMap::new(),
        min_zone: None,
        zones: Vec::new(),
        permissions: views::described(views::app_permissions(entry), &found.language),
        versions,
        revision: cloud
            .plugins
            .component_revision(DEFAULT_COMPONENT_SCOPE)
            .await?,
    };
    if let Some(record) = record.filter(|found| found.runtime != COMPONENT) {
        add_settings(&mut app, &cloud, &resolved.snapshot, &record).await?;
    }
    Ok(inertia::render("admin/App", props! { app }))
}

async fn add_settings(
    app: &mut AdminAppView,
    cloud: &Cloud,
    snapshot: &ZoneSnapshot,
    record: &InstalledPlugin,
) -> Result<()> {
    let detail = build_detail_view(cloud, snapshot, record).await?;
    app.settings = detail.plugin.config_fields;
    app.values = detail.config_values;
    app.zones = detail.zones;
    app.min_zone = Some(
        snapshot
            .policies
            .get(&(TargetKind::Plugin, record.id.clone()))
            .map_or(detail.min_zone_id, |policy| policy.min_zone_id.clone()),
    );
    Ok(())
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
    let mut versions: Vec<AdminAppVersionView> = cloud
        .plugins
        .component_inventory()
        .await?
        .into_iter()
        .filter(|row| row.plugin == id)
        .map(|row| AdminAppVersionView {
            is_current: current
                .iter()
                .any(|member| member.plugin == row.plugin && member.digest == row.digest),
            permissions: views::described(declared_by(&row), language),
            digest: row.digest,
            version: row.version,
        })
        .collect();
    versions.sort_by(|a, b| b.version.cmp(&a.version));
    Ok(versions)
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
    manager: Inject<PluginManager>,
    Valid(input): Valid<EnabledInput>,
) -> Result<Redirect> {
    if suite_apps().any(|suite| suite.id == id) {
        set_suite_app(&cloud, operator.user.id, &id, input.enabled).await?;
        return Ok(Redirect::back());
    }
    let record = installed(&cloud, &id).await?;
    if record.runtime == COMPONENT && input.enabled {
        cloud
            .plugins
            .turn_component_on(&id, Some(operator.user.id))
            .await
            .map_err(|error| component_views::runtime_failure(error.into()))?;
    } else if record.runtime == COMPONENT {
        cloud
            .plugins
            .set_component_desired_enabled(&id, false, Some(operator.user.id))
            .await?;
    } else {
        cloud.plugins.set_enabled(&id, input.enabled).await?;
        manager.reload_plugin(&id).await.map_err(map_plugin_error)?;
    }
    Ok(Redirect::back())
}

pub async fn save(
    Params(id): Params<String>,
    cloud: Inject<Cloud>,
    Valid(input): Valid<ConfigInput>,
) -> Result<Redirect> {
    let record = installed(&cloud, &id).await?;
    if record.runtime == COMPONENT {
        return Err(Failure::invalid("plugin", "this app declares no settings"));
    }
    save_settings(&cloud, &record, input).await?;
    Ok(Redirect::back())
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
    let permissions = declared_by(&row);
    let is_confirmed = permission_set(&input.permissions) == permissions.iter().cloned().collect();
    if !is_confirmed {
        return Err(Failure::from(laravel::abort_with(
            409,
            "confirm what this version may do",
        )));
    }
    let mut request = earlier(
        &cloud,
        &record,
        row,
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
    actor: i64,
    expected_revision: i64,
) -> Result<AppInstall> {
    let wiring = offer::Wiring {
        plugin: &row.plugin,
        digest: &row.digest,
        imports: &row.imports,
        exports: &row.exports,
    };
    let connected = offer::connect(cloud, &wiring).await?;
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
        expected_revision,
        turn_on: false,
        migrations: Vec::new(),
        code: Code::Stored(blob.blob_hash),
    })
}
