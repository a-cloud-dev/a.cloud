use acloud_apps::{
    ArtifactRef, Change, ComponentEdge, ComponentGrant, ComponentSubscription, Cutover,
    DEFAULT_COMPONENT_SCOPE, Trust, turn,
};
use acloud_core::Cloud;
use laravel::prelude::*;
use laravel::validation::ValidRequest;

use crate::http::handlers::admin_component_views as views;
use crate::http::{Failure, Result};
use crate::services::component_runtime::{ComponentRuntime, Switch, Target};
use crate::support::Account;
use crate::support::by::Operator;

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
    Authenticated(account): Authenticated<Account>,
    Params(registry): Params<String>,
    cloud: Inject<Cloud>,
    input: ValidRequest<RegistryTrustInput>,
) -> Result<Redirect> {
    let (input, arrived) = input.into_parts();
    let operator = Operator::arrived(&account, &arrived);
    let mut tx = cloud.base.begin();
    let whom = Trust::Registry(&registry);
    acloud_apps::trust(&mut tx, whom, input.trusted, &operator.by(&cloud))
        .await
        .map_err(views::component_failure)?;
    tx.commit().await?;
    Ok(Redirect::back())
}

pub(crate) async fn desired_state(
    Authenticated(account): Authenticated<Account>,
    Params(plugin): Params<String>,
    cloud: Inject<Cloud>,
    input: ValidRequest<DesiredInput>,
) -> Result<Redirect> {
    let (input, arrived) = input.into_parts();
    let operator = Operator::arrived(&account, &arrived);
    let mut tx = cloud.base.begin();
    turn(&mut tx, &plugin, input.enabled, &operator.by(&cloud))
        .await
        .map_err(views::component_failure)?;
    tx.commit().await?;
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
    Authenticated(account): Authenticated<Account>,
    cloud: Inject<Cloud>,
    input: ValidRequest<SubscriptionInput>,
) -> Result<Redirect> {
    let (input, arrived) = input.into_parts();
    let operator = Operator::arrived(&account, &arrived);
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
    let mut tx = cloud.base.begin();
    acloud_apps::hear(
        &mut tx,
        DEFAULT_COMPONENT_SCOPE,
        &subscription,
        &operator.by(&cloud),
    )
    .await
    .map_err(views::component_failure)?;
    tx.commit().await?;
    Ok(Redirect::back())
}

pub(crate) async fn approval(
    Authenticated(account): Authenticated<Account>,
    cloud: Inject<Cloud>,
    input: ValidRequest<ApprovalInput>,
) -> Result<Redirect> {
    let (input, arrived) = input.into_parts();
    let operator = Operator::arrived(&account, &arrived);
    let edge = ComponentEdge {
        consumer: input.consumer,
        consumer_digest: input.consumer_digest,
        interface: input.interface,
        provider: input.provider,
        provider_digest: input.provider_digest,
    };
    let change = if input.approved {
        Change::Connect(&edge)
    } else {
        Change::Disconnect(&edge)
    };
    let mut tx = cloud.base.begin();
    acloud_apps::permit(
        &mut tx,
        DEFAULT_COMPONENT_SCOPE,
        change,
        &operator.by(&cloud),
    )
    .await
    .map_err(views::component_failure)?;
    tx.commit().await?;
    Ok(Redirect::back())
}

pub(crate) async fn grant(
    Authenticated(account): Authenticated<Account>,
    cloud: Inject<Cloud>,
    input: ValidRequest<GrantInput>,
) -> Result<Redirect> {
    let (input, arrived) = input.into_parts();
    let operator = Operator::arrived(&account, &arrived);
    let grant = ComponentGrant {
        plugin: &input.plugin,
        capability: &input.capability,
        resource: input.resource.as_deref(),
    };
    let by = operator.by(&cloud);
    let change = if input.granted {
        let digest = input
            .digest
            .as_deref()
            .ok_or_else(|| Failure::invalid("digest", "required to grant"))?;
        Change::Grant(grant, digest)
    } else {
        Change::Revoke(grant)
    };
    let mut tx = cloud.base.begin();
    acloud_apps::permit(&mut tx, DEFAULT_COMPONENT_SCOPE, change, &by)
        .await
        .map_err(views::component_failure)?;
    tx.commit().await?;
    Ok(Redirect::back())
}

pub(crate) async fn activate(
    Authenticated(account): Authenticated<Account>,
    runtime: Inject<ComponentRuntime>,
    input: ValidRequest<ActivateInput>,
) -> Result<Redirect> {
    let (input, arrived) = input.into_parts();
    let operator = Operator::arrived(&account, &arrived);
    let switch = Switch {
        target: Target::Artifacts(artifacts(input.artifacts)),
        expected_revision: input.expected_revision,
        cutover: cutover(input.cutover.as_deref())?,
        operator,
    };
    apply(&runtime, switch).await
}

pub(crate) async fn rollback(
    Authenticated(account): Authenticated<Account>,
    runtime: Inject<ComponentRuntime>,
    input: ValidRequest<RollbackInput>,
) -> Result<Redirect> {
    let (input, arrived) = input.into_parts();
    let operator = Operator::arrived(&account, &arrived);
    let switch = Switch {
        target: Target::Earlier(input.generation),
        expected_revision: input.expected_revision,
        cutover: cutover(input.cutover.as_deref())?,
        operator,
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
