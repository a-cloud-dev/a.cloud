use acloud_api::{AdminAppView, AppAuthorQuestionView, AppWithdrawalView};
use acloud_apps::withdrawals::{in_effect, overrule};
use acloud_apps::{ComponentError, turn, uninstall};
use acloud_catalog::{
    Catalog, Standing, earlier, installed_permissions, subscriptions, turned_off, versions,
};
use acloud_core::Cloud;
use acloud_plugins::listing::localized;
use axum::http::HeaderMap;
use laravel::http::Response;
use laravel::inertia::{self, Page};
use laravel::prelude::*;
use laravel::validation::ValidRequest;

use serde_json::{Value, json};

use crate::http::handlers::admin_app_author;
use crate::http::handlers::admin_app_begins as begins;
use crate::http::handlers::admin_app_data as app_data;
use crate::http::handlers::admin_app_keys as keys;
use crate::http::handlers::admin_app_opens as opens;
use crate::http::handlers::admin_app_reading;
use crate::http::handlers::admin_app_servers as servers;
use crate::http::handlers::admin_component_views as component_views;
use crate::http::handlers::installing;
use crate::http::handlers::store_install::{EdgeInput, PermissionInput, edge_set, permission_set};
use crate::http::{Failure, Result};
use crate::services::catalog::{HOST, load_for};
use crate::services::component_runtime::{Asked, Engine, Outcome};
use crate::support::Account;
use crate::support::by;
use crate::support::managers::app_management;
use crate::support::props::lazy_page;

#[laravel::input]
#[validate(authenticated)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EnabledInput {
    enabled: bool,
    #[serde(default)]
    despite_withdrawal: Option<String>,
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
    runtime: Inject<Engine>,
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
                Engine::clone(&runtime),
                person.user.id,
                id,
                headers,
            ),
        ),
    ))
}

async fn app_data(
    cloud: Cloud,
    runtime: Engine,
    user_id: i64,
    id: String,
    headers: HeaderMap,
) -> Result<Value> {
    let found = load_for(&cloud, &runtime, &headers).await?;
    let entry = found
        .app(&id)
        .filter(|app| app.installed.is_some())
        .ok_or_else(|| Failure::from(laravel::abort(404)))?;
    let card = entry.card(&found.language);
    let standing = Standing::read(&mut cloud.base.snapshot().await?).await?;
    let record = standing
        .app(&id)
        .ok_or_else(|| Failure::from(laravel::abort(404)))?;
    let versions = versions(
        &standing,
        (&cloud.blobs, &HOST.intact),
        &id,
        &found.language,
    )
    .await;
    let subscriptions = subscriptions(&standing, &id, &found.language);
    let permissions = installed_permissions(&standing, entry, &found.language);
    let turned_off = turned_off(&standing, &id, &permissions, &subscriptions, &versions);
    let (secrets, secret_hosts) = keys::listed(&cloud, record, &found.language).await?;
    let made_keys = keys::made(&cloud, record, &found.language).await?;
    let servers = servers::listed(&cloud, record, &found.language).await?;
    let opens = opens::listed(&cloud, record).await?;
    let begins = begins::listed(&cloud, record, &found.language).await?;
    let works_without = works_without(&runtime, &found, &id).await;
    let reading = admin_app_reading::listed(&cloud, &id).await?;
    let (withdrawn, author_question) = said_by_source(&cloud, &id, &found.language).await?;
    let management = app_management(&cloud, &id).await?;
    let app = AdminAppView {
        publisher: entry.publisher.clone(),
        source: entry.source(),
        author_question,
        withdrawn,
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
        settings: entry.settings(&found.language),
        opens,
        begins,
        reading,
        management,
        revision: standing.revision,
    };
    let installations = installing::shown(user_id, &found).await?;
    Ok(json!({ "app": app, "installations": installations }))
}

async fn said_by_source(
    cloud: &Cloud,
    id: &str,
    language: &str,
) -> Result<(Option<AppWithdrawalView>, Option<AppAuthorQuestionView>)> {
    let withdrawn = withdrawal(cloud, id, language).await?;
    Ok((withdrawn, admin_app_author::asked(cloud, id).await?))
}

async fn withdrawal(cloud: &Cloud, id: &str, language: &str) -> Result<Option<AppWithdrawalView>> {
    let found = in_effect(&mut *cloud.connection().await?, id).await?;
    Ok(found.map(|found| {
        let reason = localized(&found.reasons, language, "").to_owned();
        AppWithdrawalView {
            version: found.version,
            reason: (!reason.is_empty()).then_some(reason),
            is_stopped: found.stops,
            is_overruled: found.is_overruled,
        }
    }))
}

async fn works_without(runtime: &Engine, found: &Catalog, id: &str) -> Vec<String> {
    let Ok(flight) = runtime.flight().await else {
        return Vec::new();
    };
    let missed = flight.works_without(id).await;
    missed
        .iter()
        .filter_map(|peer| found.app(peer))
        .map(|app| app.card(&found.language).name)
        .collect()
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
    let by = operator.by(&cloud);
    if let Some(version) = input.despite_withdrawal.filter(|_| input.enabled) {
        overrule(&mut tx, (&id, &version), &by)
            .await
            .map_err(|error| component_views::runtime_failure(error.into()))?;
    }
    turn(&mut tx, &id, input.enabled, &by)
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
    runtime: Inject<Engine>,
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
    runtime: Inject<Engine>,
    input: ValidRequest<VersionInput>,
) -> Result<Response> {
    let (input, arrived) = input.into_parts();
    let operator = by::operator(&account, &arrived);
    let gone = || Failure::from(laravel::abort(404));
    let standing = Standing::read(&mut cloud.base.snapshot().await?).await?;
    let manifest = &standing.app(&id).ok_or_else(gone)?.manifest_json;
    let name = acloud_apps::shown_name_in(manifest, "en").unwrap_or(&id);
    let earlier = earlier(&standing, &id, &input.digest, "en").ok_or_else(gone)?;
    let asked = Asked {
        name: name.to_owned(),
        app: id.clone(),
        actor: operator.id(),
        key: format!(
            "version {} {} {}",
            input.digest, input.expected_revision, input.turn_on
        ),
    };
    if let Some(reason) = earlier.blocked() {
        return Err(Failure::invalid("plugin", reason));
    }
    let permissions = permission_set(input.permissions);
    if !earlier.is_agreed(&permissions, &edge_set(input.connections)) {
        return Err(Failure::from(laravel::abort_with(
            409,
            "confirm what this version may do and use",
        )));
    }
    let order = earlier
        .order(&cloud.blobs, input.expected_revision)
        .await
        .map_err(|error| match error {
            acloud_base::Error::Invalid { field, reason } => Failure::invalid(field, reason),
            other => other.into(),
        })?;
    let turn_on = input.turn_on;
    let changes = runtime
        .changes(operator)
        .await
        .map_err(component_views::runtime_failure)?;
    installing::prepared(&headers, asked, async move {
        changes
            .install(order, turn_on)
            .await
            .map(|_| Outcome::Installed)
            .map_err(|error| component_views::runtime_failure(error).into())
    })
    .await
}
