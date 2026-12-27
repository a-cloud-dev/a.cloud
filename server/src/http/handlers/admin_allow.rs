use acloud_api::{StoreRefusal, StoreRefusalKind};
use acloud_apps::{
    ComponentEdge, ComponentGrant, ComponentSubscription, Cutover, DEFAULT_COMPONENT_SCOPE,
    Generation, InstalledComponent, Which,
};
use acloud_base::Error;
use acloud_core::Cloud;
use acloud_plugins::unversioned;
use laravel::prelude::*;
use laravel::validation::ValidRequest;

use crate::http::handlers::admin_component_views as views;
use crate::http::{Failure, Result};
use crate::services::component_runtime::{ComponentRuntime, Switch, Target};
use crate::support::Account;
use crate::support::by::{self, Operator};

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
    Authenticated(account): Authenticated<Account>,
    Params(id): Params<String>,
    cloud: Inject<Cloud>,
    runtime: Inject<ComponentRuntime>,
    input: ValidRequest<AllowInput>,
) -> Result<Redirect> {
    let (input, arrived) = input.into_parts();
    let operator = by::operator(&account, &arrived);
    let refusal = refusal(input)?;
    let active = acloud_apps::generation(
        &mut *cloud.connection().await?,
        DEFAULT_COMPONENT_SCOPE,
        Which::Active,
    )
    .await?
    .ok_or(Error::NotFound)?;
    let rows = acloud_apps::releases(&mut *cloud.connection().await?).await?;
    let current = member(&active, &rows, &id)?;
    match refusal.kind {
        StoreRefusalKind::Permission => permission(&cloud, current, &refusal, &operator).await?,
        StoreRefusalKind::Event => event(&cloud, current, &refusal, &operator).await?,
        StoreRefusalKind::Connection => {
            let provider = member(&active, &rows, &refusal.object)?;
            connection(&cloud, current, provider, &refusal.subject, &operator).await?;
            reactivate(&cloud, &runtime, active.graph.order.clone(), operator).await?;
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
        .ok_or_else(|| Error::NotFound.into())
}

async fn permission(
    cloud: &Cloud,
    current: &InstalledComponent,
    refusal: &StoreRefusal,
    operator: &Operator,
) -> Result<()> {
    let grant = ComponentGrant {
        plugin: &current.plugin,
        capability: &refusal.subject,
        resource: Some(refusal.object.as_str()).filter(|found| !found.is_empty()),
    };
    let mut tx = cloud.base.begin();
    acloud_apps::permit(
        &mut tx,
        DEFAULT_COMPONENT_SCOPE,
        acloud_apps::Change::Grant(grant, &current.digest),
        &operator.by(cloud),
    )
    .await
    .map_err(views::component_failure)?;
    Ok(tx.commit().await?)
}

async fn event(
    cloud: &Cloud,
    current: &InstalledComponent,
    refusal: &StoreRefusal,
    operator: &Operator,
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
    let mut tx = cloud.base.begin();
    acloud_apps::hear(
        &mut tx,
        DEFAULT_COMPONENT_SCOPE,
        &subscription,
        &operator.by(cloud),
    )
    .await
    .map_err(views::component_failure)?;
    Ok(tx.commit().await?)
}

async fn connection(
    cloud: &Cloud,
    consumer: &InstalledComponent,
    provider: &InstalledComponent,
    interface: &str,
    operator: &Operator,
) -> Result<()> {
    let import = consumer
        .imports
        .iter()
        .find(|import| unversioned(&import.interface) == interface)
        .ok_or(Error::NotFound)?;
    let edge = ComponentEdge {
        consumer: consumer.plugin.clone(),
        consumer_digest: consumer.digest.clone(),
        interface: import.interface.clone(),
        provider: provider.plugin.clone(),
        provider_digest: provider.digest.clone(),
    };
    let mut tx = cloud.base.begin();
    acloud_apps::permit(
        &mut tx,
        DEFAULT_COMPONENT_SCOPE,
        acloud_apps::Change::Connect(&edge),
        &operator.by(cloud),
    )
    .await
    .map_err(views::component_failure)?;
    Ok(tx.commit().await?)
}

async fn reactivate(
    cloud: &Cloud,
    runtime: &ComponentRuntime,
    members: Vec<acloud_apps::ArtifactRef>,
    operator: Operator,
) -> Result<()> {
    let switch = Switch {
        target: Target::Artifacts(members),
        expected_revision: acloud_apps::standing(
            &mut *cloud.connection().await?,
            DEFAULT_COMPONENT_SCOPE,
        )
        .await?
        .revision,
        cutover: Cutover::Drain,
    };
    let changes = runtime.changes(operator).await;
    changes
        .map_err(views::runtime_failure)?
        .switch(switch)
        .await
        .map_err(views::runtime_failure)?;
    Ok(())
}
