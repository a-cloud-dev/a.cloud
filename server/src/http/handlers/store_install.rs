use std::collections::BTreeSet;
use std::sync::Arc;

use acloud_api::{StoreConnectionView, StoreOfferView, StorePermission, StoreSubscriptionView};
use acloud_base::Error as CoreError;
use acloud_core::Cloud;
use acloud_core::plugins::{ComponentEdge, ComponentError};
use acloud_plugins::{PluginError, RegistryClient};
use axum::http::HeaderMap;
use laravel::http::Response;
use laravel::prelude::*;
use laravel::validation::ValidRequest;

use crate::http::handlers::admin_component_views as component_views;
use crate::http::handlers::installing;
use crate::http::{Failure, Result};
use crate::services::component_packages::StagingError;
use crate::services::component_runtime::{
    AppInstall, Asked, Code, ComponentRuntime, Outcome, RuntimeFailure,
};
use crate::services::store::catalog::{self, App, Offered};
use crate::services::store::package::{self, Component};
use crate::services::store::{events, offer, sync, views};
use crate::support::Account;
use crate::support::by::Operator;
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
    Authenticated(account): Authenticated<Account>,
    Params(id): Params<String>,
    headers: HeaderMap,
    cloud: Inject<Cloud>,
    client: Inject<RegistryClient>,
    runtime: Inject<ComponentRuntime>,
    input: ValidRequest<InstallAppInput>,
) -> Result<Response> {
    let (input, arrived) = input.into_parts();
    let operator = Operator::arrived(&account, &arrived);
    let found = catalog::load_for(&cloud, &runtime, &headers).await?;
    let app = found
        .apps
        .into_iter()
        .find(|app| app.id == id)
        .ok_or_else(|| Failure::from(laravel::abort(404)))?;
    let is_offered = app.offered.as_ref().is_some_and(|offered| {
        offered.registry.id == input.registry_id && offered.entry.sha256 == input.sha256
    });
    if !is_offered {
        return Err(Failure::from(laravel::abort_with(
            409,
            "the offer has changed",
        )));
    }
    let asked = Asked {
        app: id,
        name: views::card(&app, &found.language).name,
        actor: operator.id(),
        key: format!("install {input:?}"),
    };
    let order = Order {
        cloud: (*cloud).clone(),
        client: (*client).clone(),
        runtime: (*runtime).clone(),
        app,
        language: found.language,
        input,
        operator,
    };
    installing::prepared(&runtime, &headers, asked, async move {
        order.carry_out().await.map_err(laravel::Error::from)
    })
    .await
}

struct Order {
    cloud: Cloud,
    client: RegistryClient,
    runtime: ComponentRuntime,
    app: App,
    language: String,
    input: InstallAppInput,
    operator: Operator,
}

impl Order {
    async fn carry_out(self) -> Result<Outcome> {
        let offered = self
            .app
            .offered
            .as_ref()
            .ok_or_else(|| Failure::from(laravel::abort(404)))?;
        let package = package::fetch(&self.client, &offered.registry, &offered.entry)
            .await
            .map_err(failure)?;
        let installed = self.app.installed.as_ref();
        let mut current = offer::offer(
            &self.operator.by(&self.cloud),
            &self.cloud,
            offered,
            &package,
            (installed, &self.language),
        )
        .await?;
        if let Some(reason) = &current.blocked {
            return Err(Failure::invalid("plugin", reason.clone()));
        }
        let picked = chosen(&self.input, &current).filter(|_| confirms(&self.input, &current));
        let Some(picked) = picked else {
            return Ok(Outcome::Confirm(Arc::new(current)));
        };
        current.connections.extend(picked);
        let component = package.component;
        let person = self.operator.id();
        let mut request = app_install(
            offered,
            package.manifest,
            component,
            &current,
            self.operator,
        )?;
        request.turn_on = self.input.turn_on;
        self.runtime
            .flight()
            .await
            .map_err(component_views::runtime_failure)?
            .install(request)
            .await
            .map_err(refused)?;
        if plugin_page::is_in_development(&self.app.version, &offered.registry.url) {
            tell_open_pages(&self.cloud, person, &self.app.id).await;
        }
        Ok(Outcome::Installed)
    }
}

async fn tell_open_pages(cloud: &Cloud, person: i64, app: &str) {
    if let Err(error) = cloud.news.tell_edition(person, app).await {
        tracing::warn!(%error, "open pages were not told of a new edition");
    }
}

fn confirms(input: &InstallAppInput, offer: &StoreOfferView) -> bool {
    let permissions: BTreeSet<StorePermission> = offer
        .permissions
        .iter()
        .map(|view| view.permission.clone())
        .collect();
    input.expected_revision == offer.revision
        && permission_set(&input.permissions) == permissions
        && same_edges(&input.connections, &offer.connections)
        && same_subscriptions(&input.subscriptions, &offer.subscriptions)
}

fn same_subscriptions(input: &[SubscriptionInput], offered: &[StoreSubscriptionView]) -> bool {
    let shown: BTreeSet<_> = events::available(offered)
        .map(|one| (&one.consumer, &one.consumer_digest, &one.source, &one.name))
        .collect();
    let confirmed: BTreeSet<_> = input
        .iter()
        .map(|one| (&one.consumer, &one.consumer_digest, &one.source, &one.name))
        .collect();
    confirmed == shown
}

pub(super) fn same_edges(input: &[EdgeInput], offered: &[StoreConnectionView]) -> bool {
    let shown: BTreeSet<_> = offered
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
    confirmed == shown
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
    operator: Operator,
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
        migrations: component.migrations,
        page: component.page,
        page_files: component.page_files,
        registry_id: Some(offered.registry.id.clone()),
        operator,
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
        subscriptions: Some(events::approved(&offer.subscriptions)),
        expected_revision: offer.revision,
        turn_on: true,
        code: Code::New(component.code),
    })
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
            | ComponentError::LeftData { .. }
            | ComponentError::AdmissionRefused
            | ComponentError::Claimed { .. }),
        ) => Failure::invalid("plugin", foreign.to_string()),
        other => component_views::runtime_failure(other),
    }
}

fn failure(error: StagingError) -> Failure {
    match error {
        StagingError::Package(error) => package_failure(error),
        StagingError::Component(error) => refused(RuntimeFailure::Component(error)),
        StagingError::Refused(reason) => Failure::invalid("plugin", reason),
    }
}

fn package_failure(error: PluginError) -> Failure {
    match error {
        PluginError::InvalidManifest(msg)
        | PluginError::InvalidPackage(msg)
        | PluginError::InvalidSignature(msg)
        | PluginError::Runtime(msg) => Failure::invalid("plugin", msg),
        PluginError::CapabilityDenied(msg) => Failure::invalid("capability", msg),
        PluginError::NotFound(_) => Failure::from(laravel::abort(404)),
        PluginError::Core(err) => Failure::from(err),
    }
}
