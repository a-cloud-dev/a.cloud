use acloud_api::{CreatedManagerKey, WithdrawnThing};
use acloud_apps::management::{self, Ending, Owned, Withdraw};
use acloud_apps::{ComponentEdge, ComponentGrant, ComponentSubscription, give_up_set};
use acloud_core::Cloud;
use acloud_people::managers::{self, Ability, NewKey};
use axum::http::HeaderMap;
use laravel::inertia::{self, Page};
use laravel::prelude::*;
use laravel::validation::ValidRequest;

use crate::http::handlers::admin_component_views::component_failure;
use crate::http::{Failure, Result};
use crate::support::Account;
use crate::support::by;
use crate::support::managers::managers_page;
use crate::support::props::lazy_page;

#[laravel::input]
#[validate(authenticated)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct KeyInput {
    #[validate(required.message("required"), max_length(48).message("max_length::max"))]
    manager: String,
    #[validate(required.message("required"), max_length(64).message("max_length::max"))]
    name: String,
    abilities: Vec<String>,
    #[serde(default)]
    networks: Vec<String>,
    #[serde(default)]
    apps: Vec<String>,
    #[serde(default)]
    takes_over: bool,
    #[validate(min_value(1).message("min_value::min"), max_value(365).message("max_value::max"))]
    days: i64,
}

#[laravel::input]
#[validate(authenticated)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReasonInput {
    #[validate(required.message("required"), max_length(300).message("max_length::max"))]
    reason: String,
}

#[laravel::input]
#[validate(authenticated)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AllowInput {
    #[validate(required.message("required"), max_length(48).message("max_length::max"))]
    manager: String,
}

#[laravel::input]
#[validate(authenticated)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EmergencyInput {
    #[validate(required.message("required"), max_length(300).message("max_length::max"))]
    reason: String,
    withdraw: serde_json::Value,
}

fn trimmed(list: Vec<String>) -> Vec<String> {
    let trimmed = list.into_iter().map(|one| one.trim().to_owned());
    trimmed.filter(|one| !one.is_empty()).collect()
}

pub(crate) async fn show(cloud: Inject<Cloud>, headers: HeaderMap) -> Page {
    let load = managers_page(Cloud::clone(&cloud), headers);
    inertia::render(
        "admin/Managers",
        lazy_page(&["managers", "apps", "stops", "ended"], load),
    )
}

pub(crate) async fn make_key(
    Authenticated(account): Authenticated<Account>,
    cloud: Inject<Cloud>,
    input: ValidRequest<KeyInput>,
) -> Result<Response> {
    let (input, arrived) = input.into_parts();
    let operator = by::operator(&account, &arrived);
    let abilities = input.abilities.iter().map(|one| one.parse::<Ability>());
    let new = NewKey {
        manager: input.manager.trim().to_owned(),
        name: input.name,
        abilities: abilities.collect::<acloud_base::Result<_>>()?,
        networks: trimmed(input.networks),
        apps: trimmed(input.apps),
        takes_over: input.takes_over,
        days: input.days,
    };
    let mut tx = cloud.base.begin();
    let (id, secret) = managers::make_key(&mut tx, &new, &operator.by(&cloud)).await?;
    tx.commit().await?;
    let created = CreatedManagerKey { id, secret };
    Ok((StatusCode::CREATED, Json(created)).into_response())
}

pub(crate) async fn end_key(
    Authenticated(account): Authenticated<Account>,
    Params(id): Params<i64>,
    cloud: Inject<Cloud>,
    input: ValidRequest<ReasonInput>,
) -> Result<Redirect> {
    let (input, arrived) = input.into_parts();
    let operator = by::operator(&account, &arrived);
    let mut tx = cloud.base.begin();
    managers::end_key(&mut tx, id, &input.reason, &operator.by(&cloud)).await?;
    tx.commit().await?;
    Ok(Redirect::back())
}

pub(crate) async fn stop(
    Authenticated(account): Authenticated<Account>,
    Params(app): Params<String>,
    cloud: Inject<Cloud>,
    input: ValidRequest<EmergencyInput>,
) -> Result<Redirect> {
    let (input, arrived) = input.into_parts();
    let operator = by::operator(&account, &arrived);
    let thing = serde_json::from_value(input.withdraw)
        .map_err(|_| Failure::invalid("withdraw", "say what is withdrawn"))?;
    let (edge, event);
    let withdraw = match &thing {
        WithdrawnThing::App => Withdraw::App(&app),
        WithdrawnThing::Permission {
            capability,
            resource,
        } => Withdraw::Permission(ComponentGrant {
            plugin: &app,
            capability,
            resource: resource.as_deref(),
        }),
        WithdrawnThing::Connection {
            consumer_digest,
            interface,
            provider,
            provider_digest,
        } => {
            edge = ComponentEdge {
                consumer: app.clone(),
                consumer_digest: consumer_digest.clone(),
                interface: interface.clone(),
                provider: provider.clone(),
                provider_digest: provider_digest.clone(),
            };
            Withdraw::Connection(&edge)
        }
        WithdrawnThing::Event {
            consumer_digest,
            source,
            name,
        } => {
            event = ComponentSubscription {
                consumer: app.clone(),
                consumer_digest: consumer_digest.clone(),
                source: source.clone(),
                name: name.clone(),
                approved: false,
                text: None,
                sender: None,
                undeclared: false,
            };
            Withdraw::Event(&event)
        }
    };
    let mut tx = cloud.base.begin();
    management::stop(&mut tx, withdraw, &input.reason, &operator.by(&cloud))
        .await
        .map_err(component_failure)?;
    tx.commit().await?;
    Ok(Redirect::back())
}

pub(crate) async fn hand_back(
    Authenticated(account): Authenticated<Account>,
    Params(app): Params<String>,
    cloud: Inject<Cloud>,
    arrived: Request,
) -> Result<Redirect> {
    let operator = by::operator(&account, &arrived);
    let mut tx = cloud.base.begin();
    management::hand_back(&mut tx, &app, &operator.by(&cloud))
        .await
        .map_err(component_failure)?;
    tx.commit().await?;
    Ok(Redirect::back())
}

pub(crate) async fn allow_again(
    account: Authenticated<Account>,
    Params(app): Params<String>,
    cloud: Inject<Cloud>,
    input: ValidRequest<AllowInput>,
) -> Result<Redirect> {
    allowed(account, &cloud, input, Owned::App(&app)).await
}

pub(crate) async fn allow_source_again(
    account: Authenticated<Account>,
    Params(source): Params<String>,
    cloud: Inject<Cloud>,
    input: ValidRequest<AllowInput>,
) -> Result<Redirect> {
    allowed(account, &cloud, input, Owned::Source(&source)).await
}

pub(crate) async fn allow_pool_again(
    account: Authenticated<Account>,
    Params(pool): Params<String>,
    cloud: Inject<Cloud>,
    input: ValidRequest<AllowInput>,
) -> Result<Redirect> {
    allowed(account, &cloud, input, Owned::Pool(&pool)).await
}

async fn allowed(
    Authenticated(account): Authenticated<Account>,
    cloud: &Cloud,
    input: ValidRequest<AllowInput>,
    what: Owned<'_>,
) -> Result<Redirect> {
    let (input, arrived) = input.into_parts();
    let operator = by::operator(&account, &arrived);
    let mut tx = cloud.base.begin();
    management::allow_again(&mut tx, what, &input.manager, &operator.by(cloud))
        .await
        .map_err(component_failure)?;
    tx.commit().await?;
    Ok(Redirect::back())
}

pub(crate) async fn end(
    account: Authenticated<Account>,
    Params(app): Params<String>,
    cloud: Inject<Cloud>,
    arrived: Request,
) -> Result<Redirect> {
    let what = Ending::One(Owned::App(&app));
    ended(&account.0, &cloud, &arrived, what).await
}

pub(crate) async fn end_source(
    account: Authenticated<Account>,
    Params(source): Params<String>,
    cloud: Inject<Cloud>,
    arrived: Request,
) -> Result<Redirect> {
    let what = Ending::One(Owned::Source(&source));
    ended(&account.0, &cloud, &arrived, what).await
}

pub(crate) async fn end_run(
    Authenticated(account): Authenticated<Account>,
    Params((manager, set)): Params<(String, String)>,
    cloud: Inject<Cloud>,
    arrived: Request,
) -> Result<Redirect> {
    let operator = by::operator(&account, &arrived);
    let mut tx = cloud.base.begin();
    give_up_set(&mut tx, (&manager, &set), &operator.by(&cloud))
        .await
        .map_err(component_failure)?;
    tx.commit().await?;
    Ok(Redirect::back())
}

pub(crate) async fn end_all(
    account: Authenticated<Account>,
    Params(manager): Params<String>,
    cloud: Inject<Cloud>,
    arrived: Request,
) -> Result<Redirect> {
    ended(&account.0, &cloud, &arrived, Ending::AllOf(&manager)).await
}

async fn ended(
    account: &Account,
    cloud: &Cloud,
    arrived: &Request,
    what: Ending<'_>,
) -> Result<Redirect> {
    let operator = by::operator(account, arrived);
    let mut tx = cloud.base.begin();
    management::end(&mut tx, what, &operator.by(cloud))
        .await
        .map_err(component_failure)?;
    tx.commit().await?;
    Ok(Redirect::back())
}
