use acloud_core::Cloud;
use acloud_core::plugins::{
    ArtifactRef, ComponentEdge, ComponentGrant, ComponentSubscription, Cutover,
    DEFAULT_COMPONENT_SCOPE,
};
use laravel::prelude::*;
use laravel::validation::Valid;

use crate::http::handlers::admin_component_views as views;
use crate::http::{Failure, Result};
use crate::services::component_runtime::{ComponentRuntime, Switch, Target};
use crate::support::Account;

#[laravel::input]
#[validate(authenticated)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RegistryTrustInput {
    trusted: bool,
}

#[laravel::input]
#[validate(authenticated)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DesiredInput {
    enabled: bool,
}

#[laravel::input]
#[validate(authenticated)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ApprovalInput {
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
    approved: bool,
}

#[laravel::input]
#[validate(authenticated)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GrantInput {
    #[validate(required)]
    plugin: String,
    #[serde(default)]
    digest: Option<String>,
    #[validate(required)]
    capability: String,
    #[serde(default)]
    resource: Option<String>,
    granted: bool,
}

#[laravel::input]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArtifactInput {
    #[validate(required)]
    plugin: String,
    #[validate(required)]
    digest: String,
}

#[laravel::input]
#[validate(authenticated)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ActivateInput {
    artifacts: Vec<ArtifactInput>,
    expected_revision: i64,
    #[serde(default)]
    cutover: Option<String>,
}

#[laravel::input]
#[validate(authenticated)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RollbackInput {
    generation: i64,
    expected_revision: i64,
    #[serde(default)]
    cutover: Option<String>,
}

pub(crate) async fn registry_trust(
    Authenticated(operator): Authenticated<Account>,
    Params(registry): Params<String>,
    cloud: Inject<Cloud>,
    Valid(input): Valid<RegistryTrustInput>,
) -> Result<Redirect> {
    cloud
        .plugins
        .set_component_registry_trust(&registry, input.trusted, Some(operator.user.id))
        .await?;
    Ok(Redirect::back())
}

pub(crate) async fn desired_state(
    Authenticated(operator): Authenticated<Account>,
    Params(plugin): Params<String>,
    cloud: Inject<Cloud>,
    Valid(input): Valid<DesiredInput>,
) -> Result<Redirect> {
    cloud
        .plugins
        .set_component_desired_enabled(&plugin, input.enabled, Some(operator.user.id))
        .await?;
    Ok(Redirect::back())
}

#[laravel::input]
#[validate(authenticated)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SubscriptionInput {
    #[validate(required)]
    consumer: String,
    #[validate(required)]
    consumer_digest: String,
    #[validate(required)]
    source: String,
    #[validate(required)]
    name: String,
    approved: bool,
}

pub(crate) async fn subscription(
    Authenticated(operator): Authenticated<Account>,
    cloud: Inject<Cloud>,
    Valid(input): Valid<SubscriptionInput>,
) -> Result<Redirect> {
    let subscription = ComponentSubscription {
        consumer: input.consumer,
        consumer_digest: input.consumer_digest,
        source: input.source,
        name: input.name,
        approved: input.approved,
        text: None,
        sender: None,
        undeclared: false,
    };
    cloud
        .plugins
        .set_component_subscription(
            DEFAULT_COMPONENT_SCOPE,
            &subscription,
            Some(operator.user.id),
        )
        .await
        .map_err(views::component_failure)?;
    Ok(Redirect::back())
}

pub(crate) async fn approval(
    Authenticated(operator): Authenticated<Account>,
    cloud: Inject<Cloud>,
    Valid(input): Valid<ApprovalInput>,
) -> Result<Redirect> {
    let edge = ComponentEdge {
        consumer: input.consumer,
        consumer_digest: input.consumer_digest,
        interface: input.interface,
        provider: input.provider,
        provider_digest: input.provider_digest,
    };
    cloud
        .plugins
        .set_component_approval(
            DEFAULT_COMPONENT_SCOPE,
            &edge,
            input.approved,
            Some(operator.user.id),
        )
        .await
        .map_err(views::component_failure)?;
    Ok(Redirect::back())
}

pub(crate) async fn grant(
    Authenticated(operator): Authenticated<Account>,
    cloud: Inject<Cloud>,
    Valid(input): Valid<GrantInput>,
) -> Result<Redirect> {
    let grant = ComponentGrant {
        scope: DEFAULT_COMPONENT_SCOPE,
        plugin: &input.plugin,
        capability: &input.capability,
        resource: input.resource.as_deref(),
    };
    let actor = Some(operator.user.id);
    if input.granted {
        let digest = input
            .digest
            .as_deref()
            .ok_or_else(|| Failure::invalid("digest", "required to grant"))?;
        cloud
            .plugins
            .grant_component_capability(&grant, digest, actor)
            .await
    } else {
        cloud
            .plugins
            .revoke_component_capability(&grant, actor)
            .await
    }
    .map_err(views::component_failure)?;
    Ok(Redirect::back())
}

pub(crate) async fn activate(
    Authenticated(operator): Authenticated<Account>,
    runtime: Inject<ComponentRuntime>,
    Valid(input): Valid<ActivateInput>,
) -> Result<Redirect> {
    let switch = Switch {
        target: Target::Artifacts(artifacts(input.artifacts)),
        expected_revision: input.expected_revision,
        cutover: cutover(input.cutover.as_deref())?,
        actor: operator.user.id,
    };
    apply(&runtime, switch).await
}

pub(crate) async fn rollback(
    Authenticated(operator): Authenticated<Account>,
    runtime: Inject<ComponentRuntime>,
    Valid(input): Valid<RollbackInput>,
) -> Result<Redirect> {
    let switch = Switch {
        target: Target::Earlier(input.generation),
        expected_revision: input.expected_revision,
        cutover: cutover(input.cutover.as_deref())?,
        actor: operator.user.id,
    };
    apply(&runtime, switch).await
}

async fn apply(runtime: &ComponentRuntime, switch: Switch) -> Result<Redirect> {
    let flight = runtime.flight().await.map_err(views::runtime_failure)?;
    flight
        .switch(switch)
        .await
        .map_err(views::runtime_failure)?;
    Ok(Redirect::back())
}

fn artifacts(input: Vec<ArtifactInput>) -> Vec<ArtifactRef> {
    input
        .into_iter()
        .map(|artifact| ArtifactRef::new(artifact.plugin, artifact.digest))
        .collect()
}

fn cutover(input: Option<&str>) -> Result<Cutover> {
    match input {
        None | Some("drain") => Ok(Cutover::Drain),
        Some("revoke") => Ok(Cutover::Revoke),
        Some(_) => Err(Failure::invalid("cutover", "use drain or revoke")),
    }
}
