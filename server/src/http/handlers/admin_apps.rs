use acloud_api::{AdminAppVersionView, AdminAppView, StorePermission, StorePermissionView};
use acloud_apps::{
    ArtifactRef, ComponentEdge, ComponentError, DEFAULT_COMPONENT_SCOPE, InstalledComponent,
    InstalledPlugin, Which, turn, uninstall,
};
use acloud_core::Cloud;
use acloud_plugins::PluginManifest;
use acloud_rights::Refusals;
use axum::http::HeaderMap;
use laravel::http::Response;
use laravel::inertia::{self, Page};
use laravel::prelude::*;
use laravel::validation::ValidRequest;

use serde_json::{Value, json};

use crate::http::handlers::admin_app_data as app_data;
use crate::http::handlers::admin_app_keys as keys;
use crate::http::handlers::admin_app_opens as opens;
use crate::http::handlers::admin_app_servers as servers;
use crate::http::handlers::admin_component_views as component_views;
use crate::http::handlers::installing;
use crate::http::handlers::store_install::{
    EdgeInput, PermissionInput, permission_set, same_edges,
};
use crate::http::{Failure, Result};
use crate::services::component_runtime::{AppInstall, Asked, Code, ComponentRuntime, Outcome};
use crate::services::store::catalog::{self, App};
use crate::services::store::connections::{Connected, Wiring, connect};
use crate::services::store::{events, settings, turned_off, views};
use crate::support::Account;
use crate::support::by::Operator;
use crate::support::props::lazy_page;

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

pub(crate) async fn show(
    Authenticated(person): Authenticated<Account>,
    runtime: Inject<ComponentRuntime>,
    Params(id): Params<String>,
    headers: HeaderMap,
    cloud: Inject<Cloud>,
) -> Result<Page> {
    Ok(inertia::render(
        "admin/App",
        lazy_page(
            &["app", "installations"],
            app_data(
                Cloud::clone(&cloud),
                ComponentRuntime::clone(&runtime),
                person.user.id,
                id,
                headers,
            ),
        ),
    ))
}

async fn app_data(
    cloud: Cloud,
    runtime: ComponentRuntime,
    user_id: i64,
    id: String,
    headers: HeaderMap,
) -> Result<Value> {
    let found = catalog::load_for(&cloud, &runtime, &headers).await?;
    let entry = found
        .apps
        .iter()
        .find(|app| app.id == id && app.installed.is_some())
        .ok_or_else(|| Failure::from(laravel::abort(404)))?;
    let card = views::card(entry, &found.language);
    let record = installed(&cloud, &id).await?;
    let versions = versions(&cloud, &id, &found.language).await?;
    let subscriptions = events::installed(&cloud, &id, &found.language).await?;
    let refused =
        acloud_rights::refusals(&mut *cloud.connection().await?, DEFAULT_COMPONENT_SCOPE).await?;
    let permissions = permissions_shown(entry, &record, &refused, &found.language);
    let turned_off =
        turned_off::listed(&cloud, &id, &permissions, &subscriptions, &versions).await?;
    let (secrets, secret_hosts) = keys::listed(&cloud, &record, &found.language).await?;
    let made_keys = keys::made(&cloud, &record, &found.language).await?;
    let servers = servers::listed(&cloud, &record, &found.language).await?;
    let opens = opens::listed(&cloud, &record).await?;
    let works_without = works_without(&runtime, &found, &id).await;
    let app = AdminAppView {
        works_without,
        is_enabled: !card.is_off,
        installed_version: record.version.clone(),
        card,
        permissions,
        subscriptions,
        turned_off,
        versions,
        secrets,
        secret_hosts,
        keys: made_keys,
        servers,
        settings: settings::listed(entry, &found.language),
        opens,
        revision: revision(&cloud).await?,
    };
    let installations = installing::shown(&runtime, user_id, &found).await;
    Ok(json!({ "app": app, "installations": installations }))
}

async fn revision(cloud: &Cloud) -> Result<i64> {
    let mut c = cloud.connection().await?;
    let standing = acloud_apps::standing(&mut c, DEFAULT_COMPONENT_SCOPE).await?;
    Ok(standing.revision)
}

async fn works_without(
    runtime: &ComponentRuntime,
    found: &catalog::Catalog,
    id: &str,
) -> Vec<String> {
    let Ok(flight) = runtime.flight().await else {
        return Vec::new();
    };
    let missed = flight.works_without(id).await;
    missed
        .iter()
        .filter_map(|peer| found.apps.iter().find(|app| &app.id == peer))
        .map(|app| views::card(app, &found.language).name)
        .collect()
}

fn permissions_shown(
    entry: &App,
    record: &InstalledPlugin,
    refused: &Refusals,
    language: &str,
) -> Vec<StorePermissionView> {
    let mut permissions = views::described(permissions_of(entry, record), language);
    turned_off::mark(refused, &record.id, &mut permissions);
    if let Some(manifest) = catalog::manifest_of(record) {
        views::explain(&mut permissions, &manifest, language);
    }
    permissions
}

fn permissions_of(entry: &App, record: &InstalledPlugin) -> Vec<StorePermission> {
    match catalog::manifest_of(record) {
        Some(manifest) => views::declared(&manifest).into_iter().collect(),
        None => views::app_permissions(entry),
    }
}

async fn installed(cloud: &Cloud, id: &str) -> Result<InstalledPlugin> {
    acloud_apps::installed_app(&mut *cloud.connection().await?, id)
        .await?
        .ok_or_else(|| Failure::from(laravel::abort(404)))
}

async fn versions(cloud: &Cloud, id: &str, language: &str) -> Result<Vec<AdminAppVersionView>> {
    let current = current_members(cloud).await?;
    let rows = acloud_apps::releases(&mut *cloud.connection().await?).await?;
    let mut versions = Vec::new();
    for row in rows.into_iter().filter(|row| row.plugin == id) {
        let connected = connected(cloud, &row, language).await?;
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

async fn connected(cloud: &Cloud, row: &InstalledComponent, language: &str) -> Result<Connected> {
    let wiring = Wiring {
        plugin: &row.plugin,
        digest: &row.digest,
        imports: &row.imports,
        exports: &row.exports,
        manifest: &row.manifest,
        language,
    };
    Ok(connect(cloud, &wiring).await?)
}

async fn current_members(cloud: &Cloud) -> Result<Vec<ArtifactRef>> {
    Ok(acloud_apps::generation(
        &mut *cloud.connection().await?,
        DEFAULT_COMPONENT_SCOPE,
        Which::Active,
    )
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
    Authenticated(account): Authenticated<Account>,
    Params(id): Params<String>,
    cloud: Inject<Cloud>,
    input: ValidRequest<EnabledInput>,
) -> Result<Redirect> {
    let (input, arrived) = input.into_parts();
    let operator = Operator::arrived(&account, &arrived);
    let mut tx = cloud.base.begin();
    turn(&mut tx, &id, input.enabled, &operator.by(&cloud))
        .await
        .map_err(|error| component_views::runtime_failure(error.into()))?;
    tx.commit().await?;
    Ok(Redirect::back())
}

#[laravel::query]
pub(crate) struct RemoveQuery {
    data: Option<String>,
}

pub(crate) async fn remove(
    Authenticated(account): Authenticated<Account>,
    Params(id): Params<String>,
    Query(query): Query<RemoveQuery>,
    runtime: Inject<ComponentRuntime>,
    cloud: Inject<Cloud>,
    arrived: Request,
) -> Result<Redirect> {
    let operator = Operator::arrived(&account, &arrived);
    let mut tx = cloud.base.begin();
    uninstall(&mut tx, &id, &operator.by(&cloud))
        .await
        .map_err(|error| match error {
            ComponentError::Core(acloud_base::Error::Invalid { reason, .. }) => {
                Failure::from(laravel::abort_with(409, reason))
            }
            ComponentError::Core(error) => error.into(),
            other => component_views::runtime_failure(other.into()),
        })?;
    tx.commit().await?;
    if query.data.as_deref() == Some("delete") {
        app_data::delete(&runtime, &id, &operator).await?;
    }
    Ok(Redirect::to("/store?section=installed"))
}

pub(crate) async fn set_version(
    Authenticated(account): Authenticated<Account>,
    Params(id): Params<String>,
    headers: HeaderMap,
    cloud: Inject<Cloud>,
    runtime: Inject<ComponentRuntime>,
    input: ValidRequest<VersionInput>,
) -> Result<Response> {
    let (input, arrived) = input.into_parts();
    let operator = Operator::arrived(&account, &arrived);
    let record = installed(&cloud, &id).await?;
    let row = acloud_apps::releases(&mut *cloud.connection().await?)
        .await?
        .into_iter()
        .find(|row| row.plugin == id && row.digest == input.digest)
        .ok_or_else(|| Failure::from(laravel::abort(404)))?;
    let connected = connected(&cloud, &row, "en").await?;
    let is_confirmed = permission_set(&input.permissions)
        == declared_by(&row).into_iter().collect()
        && same_edges(&input.connections, &connected.connections);
    if !is_confirmed {
        return Err(Failure::from(laravel::abort_with(
            409,
            "confirm what this version may do and use",
        )));
    }
    let actor = operator.id();
    let mut request = earlier(
        &cloud,
        &record,
        row,
        connected,
        operator,
        input.expected_revision,
    )
    .await?;
    request.turn_on = input.turn_on;
    let asked = Asked {
        app: id,
        name: catalog::name_of(&record),
        actor,
        key: format!(
            "version {} {} {}",
            input.digest, input.expected_revision, input.turn_on
        ),
    };
    let flight = runtime
        .flight()
        .await
        .map_err(component_views::runtime_failure)?;
    installing::prepared(&runtime, &headers, asked, async move {
        flight
            .install(request)
            .await
            .map(|_| Outcome::Installed)
            .map_err(|error| component_views::runtime_failure(error).into())
    })
    .await
}

async fn earlier(
    cloud: &Cloud,
    record: &InstalledPlugin,
    row: InstalledComponent,
    connected: Connected,
    operator: Operator,
    expected_revision: i64,
) -> Result<AppInstall> {
    if let Some(missing) = connected.unresolved() {
        return Err(Failure::invalid("plugin", missing));
    }
    let blob = acloud_apps::blobs(
        &mut *cloud.connection().await?,
        &[ArtifactRef::new(row.plugin.clone(), row.digest.clone())],
    )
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
        operator,
        artwork: None,
        page: None,
        page_files: Vec::new(),
        subscriptions: None,
        expected_revision,
        turn_on: false,
        migrations: Vec::new(),
        code: Code::Stored(blob.blob_hash),
    })
}
