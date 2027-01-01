use std::collections::BTreeSet;
use std::sync::Arc;

use acloud_api::{StoreChoice, StorePermission, StoreSubscription};
use acloud_apps::{ComponentEdge, ComponentError, Install};
use acloud_base::Error as CoreError;
use acloud_catalog::{Answer, Arrival, Offered, PackageError, agreed, fetch, offer, order};
use acloud_core::Cloud;
use acloud_plugins::{PluginError, RegistryClient};
use axum::http::HeaderMap;
use laravel::http::Response;
use laravel::prelude::*;
use laravel::validation::ValidRequest;

use crate::http::handlers::admin_component_views as component_views;
use crate::http::handlers::installing;
use crate::http::{Failure, Result};
use crate::services::catalog::{at, load_for};
use crate::services::component_runtime::{Asked, Engine, Outcome, RuntimeFailure};
use crate::support::Account;
use crate::support::by::{self, Operator};
use crate::support::plugin_page;

#[laravel::input]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[derive(Debug)]
pub struct PermissionInput {
    #[validate(required)]
    capability: String,
    #[serde(default)]
    resource: Option<String>,
}

#[laravel::input]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[derive(Debug)]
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
#[derive(Debug)]
pub struct ChoiceInput {
    #[validate(required)]
    interface: String,
    #[validate(required)]
    provider: String,
}

#[laravel::input]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[derive(Debug)]
pub struct SubscriptionInput {
    #[validate(required)]
    consumer: String,
    #[validate(required)]
    consumer_digest: String,
    #[validate(required)]
    source: String,
    #[validate(required)]
    name: String,
}

#[laravel::input]
#[validate(authenticated)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[derive(Debug)]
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
    subscriptions: Vec<SubscriptionInput>,
    #[serde(default)]
    turn_on: bool,
}

pub(super) fn permission_set(input: Vec<PermissionInput>) -> BTreeSet<StorePermission> {
    let wanted = input.into_iter().map(|wanted| StorePermission {
        capability: wanted.capability,
        resource: wanted.resource,
    });
    wanted.collect()
}

pub(super) fn edge_set(input: Vec<EdgeInput>) -> BTreeSet<ComponentEdge> {
    let edges = input.into_iter().map(|edge| ComponentEdge {
        consumer: edge.consumer,
        consumer_digest: edge.consumer_digest,
        interface: edge.interface,
        provider: edge.provider,
        provider_digest: edge.provider_digest,
    });
    edges.collect()
}

fn answer(input: InstallAppInput) -> Answer {
    let choices = input.choices.into_iter().map(|choice| StoreChoice {
        interface: choice.interface,
        provider: choice.provider,
    });
    let subscriptions = input
        .subscriptions
        .into_iter()
        .map(|one| StoreSubscription {
            consumer: one.consumer,
            consumer_digest: one.consumer_digest,
            source: one.source,
            name: one.name,
        });
    Answer {
        revision: input.expected_revision,
        permissions: permission_set(input.permissions),
        connections: edge_set(input.connections),
        choices: choices.collect(),
        subscriptions: subscriptions.collect(),
    }
}

pub(crate) async fn install(
    Authenticated(account): Authenticated<Account>,
    Params(id): Params<String>,
    headers: HeaderMap,
    cloud: Inject<Cloud>,
    client: Inject<RegistryClient>,
    runtime: Inject<Engine>,
    input: ValidRequest<InstallAppInput>,
) -> Result<Response> {
    let (input, arrived) = input.into_parts();
    let operator = by::operator(&account, &arrived);
    let arrival = Arrival::read(&cloud.base).await?;
    let found = load_for(&cloud, &runtime, &headers).await?;
    let app = found
        .apps
        .into_iter()
        .find(|app| app.id == id)
        .ok_or_else(|| Failure::from(laravel::abort(404)))?;
    let name = app.card(&found.language).name;
    let offered = app
        .offer_of(&input.registry_id, &input.sha256)
        .ok_or_else(|| Failure::from(laravel::abort_with(409, "the offer has changed")))?;
    let asked = Asked {
        app: id,
        name,
        actor: operator.id(),
        key: format!("install {input:?}"),
    };
    let wanted = Wanted {
        cloud: (*cloud).clone(),
        client: (*client).clone(),
        runtime: (*runtime).clone(),
        offered,
        language: found.language,
        turn_on: input.turn_on,
        arrival,
        answer: answer(input),
        operator,
    };
    installing::prepared(&headers, asked, async move {
        Box::pin(wanted.install())
            .await
            .map_err(laravel::Error::from)
    })
    .await
}

struct Wanted {
    cloud: Cloud,
    client: RegistryClient,
    runtime: Engine,
    offered: Offered,
    language: String,
    turn_on: bool,
    arrival: Arrival,
    answer: Answer,
    operator: Operator,
}

impl Wanted {
    async fn install(self) -> Result<Outcome> {
        let at = at(&self.cloud, &self.client);
        let by = self.operator.by(&self.cloud);
        let package = fetch(&at, &self.offered).await.map_err(failure)?;
        let now = Arrival::read(&self.cloud.base).await?;
        let current = offer(&at, &by, &self.offered, &package, &self.language).await?;
        if let Some(reason) = &current.blocked {
            return Err(Failure::invalid("plugin", reason.clone()));
        }
        let answer = self.arrival.carried_to(&now, self.answer);
        let Some(agreed) = agreed(&current, answer) else {
            return Ok(Outcome::Confirm(Arc::new(current)));
        };
        let person = self.operator.id();
        let Offered {
            registry, entry, ..
        } = &self.offered;
        let is_in_development = plugin_page::is_in_development(&entry.version, &registry.url);
        let order = Install {
            is_in_development,
            ..order(&self.offered, package, agreed).map_err(failure)?
        };
        let changes = self.runtime.changes(self.operator).await;
        changes
            .map_err(component_views::runtime_failure)?
            .install(order, self.turn_on)
            .await
            .map_err(refused)?;
        if is_in_development {
            tell_open_pages(&self.cloud, person, &entry.id).await;
        }
        Ok(Outcome::Installed)
    }
}

async fn tell_open_pages(cloud: &Cloud, person: i64, app: &str) {
    if let Err(error) = cloud.news.tell_edition(person, app).await {
        tracing::warn!(%error, "open pages were not told of a new edition");
    }
}

fn refused(error: RuntimeFailure) -> Failure {
    match error {
        RuntimeFailure::Component(ComponentError::Conflict { .. }) => Failure::invalid(
            "plugin",
            "The apps were changed at the same time. Try again.",
        ),
        RuntimeFailure::Core(CoreError::Invalid { field, reason })
        | RuntimeFailure::Component(ComponentError::Core(CoreError::Invalid { field, reason })) => {
            Failure::invalid("plugin", format!("{field}: {reason}"))
        }
        RuntimeFailure::Component(
            foreign @ (ComponentError::ForeignPublisher { .. }
            | ComponentError::OtherSource { .. }
            | ComponentError::OtherAuthor { .. }
            | ComponentError::LeftByOtherAuthor { .. }
            | ComponentError::LeftData { .. }
            | ComponentError::AdmissionRefused
            | ComponentError::Claimed { .. }),
        ) => Failure::invalid("plugin", foreign.to_string()),
        other => component_views::runtime_failure(other),
    }
}

fn failure(error: PackageError) -> Failure {
    match error {
        PackageError::Package(error) => package_failure(error),
        PackageError::Component(error) => refused(RuntimeFailure::Component(error)),
        PackageError::Refused(reason) => Failure::invalid("plugin", reason),
    }
}

fn package_failure(error: PluginError) -> Failure {
    match error {
        PluginError::InvalidManifest(msg)
        | PluginError::InvalidPackage(msg)
        | PluginError::InvalidSignature(msg)
        | PluginError::Runtime(msg) => Failure::invalid("plugin", msg),
        PluginError::CapabilityDenied(msg) => Failure::invalid("capability", msg),
        PluginError::Token(fault) => Failure::invalid("token", fault.to_string()),
        PluginError::NotFound(_) => Failure::from(laravel::abort(404)),
        PluginError::Core(err) => Failure::from(err),
    }
}
