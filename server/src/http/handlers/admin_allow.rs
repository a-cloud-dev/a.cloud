use acloud_api::{StoreRefusal, StoreRefusalKind};
use acloud_core::Cloud;
use acloud_core::plugins::{
    ComponentEdge, ComponentGrant, ComponentSubscription, Cutover, DEFAULT_COMPONENT_SCOPE,
    Generation, InstalledComponent,
};
use acloud_plugins::unversioned;
use laravel::prelude::*;
use laravel::validation::Valid;

use crate::http::handlers::admin_component_views as views;
use crate::http::{Failure, Result};
use crate::services::component_runtime::{ComponentRuntime, Switch, Target};
use crate::support::Account;

#[laravel::input]
#[validate(authenticated)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AllowInput {
    #[validate(required)]
    kind: String,
    #[validate(required)]
    subject: String,
    #[serde(default)]
    object: Option<String>,
}

pub(crate) async fn allow(
    Authenticated(operator): Authenticated<Account>,
    Params(id): Params<String>,
    cloud: Inject<Cloud>,
    runtime: Inject<ComponentRuntime>,
    Valid(input): Valid<AllowInput>,
) -> Result<Redirect> {
    let refusal = refusal(input)?;
    let actor = operator.user.id;
    let active = cloud
        .plugins
        .active_component_generation(DEFAULT_COMPONENT_SCOPE)
        .await?
        .ok_or_else(|| Failure::from(laravel::abort(404)))?;
    let rows = cloud.plugins.component_inventory().await?;
    let current = member(&active, &rows, &id)?;
    match refusal.kind {
        StoreRefusalKind::Permission => permission(&cloud, current, &refusal, actor).await?,
        StoreRefusalKind::Event => event(&cloud, current, &refusal, actor).await?,
        StoreRefusalKind::Connection => {
            let provider = member(&active, &rows, &refusal.object)?;
            connection(&cloud, current, provider, &refusal.subject, actor).await?;
            reactivate(&cloud, &runtime, active.graph.order.clone(), actor).await?;
        }
    }
    Ok(Redirect::back())
}

fn refusal(input: AllowInput) -> Result<StoreRefusal> {
    let kind = serde_json::from_value(serde_json::Value::String(input.kind))
        .map_err(|_| Failure::invalid("kind", "unknown"))?;
    Ok(StoreRefusal {
        kind,
        subject: input.subject,
        object: input.object.unwrap_or_default(),
    })
}

fn member<'a>(
    active: &Generation,
    rows: &'a [InstalledComponent],
    plugin: &str,
) -> Result<&'a InstalledComponent> {
    active
        .graph
        .order
        .iter()
        .find(|member| member.plugin == plugin)
        .and_then(|member| {
            rows.iter()
                .find(|row| row.plugin == member.plugin && row.digest == member.digest)
        })
        .ok_or_else(|| Failure::from(laravel::abort(404)))
}

async fn permission(
    cloud: &Cloud,
    current: &InstalledComponent,
    refusal: &StoreRefusal,
    actor: i64,
) -> Result<()> {
    let grant = ComponentGrant {
        scope: DEFAULT_COMPONENT_SCOPE,
        plugin: &current.plugin,
        capability: &refusal.subject,
        resource: Some(refusal.object.as_str()).filter(|found| !found.is_empty()),
    };
    cloud
        .plugins
        .grant_component_capability(&grant, &current.digest, Some(actor))
        .await
        .map_err(views::component_failure)
}

async fn event(
    cloud: &Cloud,
    current: &InstalledComponent,
    refusal: &StoreRefusal,
    actor: i64,
) -> Result<()> {
    let subscription = ComponentSubscription {
        consumer: current.plugin.clone(),
        consumer_digest: current.digest.clone(),
        source: refusal.object.clone(),
        name: refusal.subject.clone(),
        approved: true,
        text: None,
        sender: None,
        undeclared: false,
    };
    cloud
        .plugins
        .set_component_subscription(DEFAULT_COMPONENT_SCOPE, &subscription, Some(actor))
        .await
        .map_err(views::component_failure)
}

async fn connection(
    cloud: &Cloud,
    consumer: &InstalledComponent,
    provider: &InstalledComponent,
    interface: &str,
    actor: i64,
) -> Result<()> {
    let import = consumer
        .imports
        .iter()
        .find(|import| unversioned(&import.interface) == interface)
        .ok_or_else(|| Failure::from(laravel::abort(404)))?;
    let edge = ComponentEdge {
        consumer: consumer.plugin.clone(),
        consumer_digest: consumer.digest.clone(),
        interface: import.interface.clone(),
        provider: provider.plugin.clone(),
        provider_digest: provider.digest.clone(),
    };
    cloud
        .plugins
        .set_component_approval(DEFAULT_COMPONENT_SCOPE, &edge, true, Some(actor))
        .await
        .map_err(views::component_failure)
}

async fn reactivate(
    cloud: &Cloud,
    runtime: &ComponentRuntime,
    members: Vec<acloud_core::plugins::ArtifactRef>,
    actor: i64,
) -> Result<()> {
    let switch = Switch {
        target: Target::Artifacts(members),
        expected_revision: cloud
            .plugins
            .component_revision(DEFAULT_COMPONENT_SCOPE)
            .await?,
        cutover: Cutover::Drain,
        actor,
    };
    let flight = runtime.flight().await.map_err(views::runtime_failure)?;
    flight
        .switch(switch)
        .await
        .map_err(views::runtime_failure)?;
    Ok(())
}
