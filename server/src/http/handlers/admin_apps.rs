use acloud_api::{AdminAppView, StorePermission, StorePermissionView};
use acloud_apps::{ComponentError, InstalledPlugin, turn, uninstall};
use acloud_core::Cloud;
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
use crate::http::handlers::store_install::{EdgeInput, PermissionInput, edge_set, permission_set};
use crate::http::{Failure, Result};
use crate::services::catalog::{installation, load_for};
use crate::services::component_runtime::{Asked, ComponentRuntime, Outcome};
use crate::services::store::catalog::{self, App};
use crate::services::store::earlier::{earlier, versions};
use crate::services::store::standing::Standing;
use crate::services::store::{events, settings, turned_off, views};
use crate::support::Account;
use crate::support::by;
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
    let found = load_for(&cloud, &runtime, &headers).await?;
    let entry = found
        .apps
        .iter()
        .find(|app| app.id == id && app.installed.is_some())
        .ok_or_else(|| Failure::from(laravel::abort(404)))?;
    let card = views::card(entry, &found.language);
    let standing = Standing::read(&mut cloud.base.snapshot().await?).await?;
    let record = standing
        .app(&id)
        .ok_or_else(|| Failure::from(laravel::abort(404)))?;
    let versions = versions(&standing, &id, &found.language);
    let subscriptions = events::installed(&standing, &id, &found.language);
    let permissions = permissions_shown(entry, record, &standing.refused, &found.language);
    let turned_off = turned_off::listed(&standing, &id, &permissions, &subscriptions, &versions);
    let (secrets, secret_hosts) = keys::listed(&cloud, record, &found.language).await?;
    let made_keys = keys::made(&cloud, record, &found.language).await?;
    let servers = servers::listed(&cloud, record, &found.language).await?;
    let opens = opens::listed(&cloud, record).await?;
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
        revision: standing.revision,
    };
    let installations = installing::shown(&runtime, user_id, &found);
    Ok(json!({ "app": app, "installations": installations }))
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

pub async fn set_enabled(
    Authenticated(account): Authenticated<Account>,
    Params(id): Params<String>,
    cloud: Inject<Cloud>,
    input: ValidRequest<EnabledInput>,
) -> Result<Redirect> {
    let (input, arrived) = input.into_parts();
    let operator = by::operator(&account, &arrived);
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
    let operator = by::operator(&account, &arrived);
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
    let operator = by::operator(&account, &arrived);
    let gone = || Failure::from(laravel::abort(404));
    let standing = Standing::read(&mut cloud.base.snapshot().await?).await?;
    let name = catalog::name_of(standing.app(&id).ok_or_else(gone)?);
    let earlier = earlier(&standing, &id, &input.digest, "en").ok_or_else(gone)?;
    let asked = Asked {
        app: id,
        name,
        actor: operator.id(),
        key: format!(
            "version {} {} {}",
            input.digest, input.expected_revision, input.turn_on
        ),
    };
    let permissions = permission_set(input.permissions);
    if !earlier.is_agreed(&permissions, &edge_set(input.connections)) {
        return Err(Failure::from(laravel::abort_with(
            409,
            "confirm what this version may do and use",
        )));
    }
    if let Some(reason) = earlier.blocked() {
        return Err(Failure::invalid("plugin", reason));
    }
    let order = earlier.order(&cloud.base, input.expected_revision).await?;
    let request = installation(order, operator, input.turn_on);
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
