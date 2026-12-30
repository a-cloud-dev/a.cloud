use acloud_api::AdminReadingView;
use acloud_apps::{Change, ComponentGrant, DEFAULT_COMPONENT_SCOPE, Which};
use acloud_base::Error;
use acloud_core::Cloud;
use acloud_platform::drop_readings;
use laravel::prelude::*;
use laravel::validation::ValidRequest;

use crate::http::Result;
use crate::http::handlers::admin_component_views as views;
use crate::http::handlers::plugin_choices::{gifts, refused};
use crate::support::Account;
use crate::support::by;

const READ_ALL: &str = "read-all";

#[laravel::input]
#[validate(authenticated)]
#[serde(deny_unknown_fields)]
pub struct AllowedInput {
    allowed: bool,
}

pub(crate) async fn listed(cloud: &Cloud, plugin: &str) -> Result<Option<AdminReadingView>> {
    let found = gifts(cloud).reading_switch(plugin).await.map_err(refused)?;
    Ok((!found.asks.is_empty()).then_some(AdminReadingView {
        kinds: found.asks,
        is_allowed: found.is_allowed,
        people: found.people,
    }))
}

async fn live_digest(cloud: &Cloud, plugin: &str) -> Result<String> {
    let active = acloud_apps::generation(
        &mut *cloud.connection().await?,
        DEFAULT_COMPONENT_SCOPE,
        Which::Active,
    )
    .await?
    .ok_or(Error::NotFound)?;
    let member = active
        .graph
        .order
        .into_iter()
        .find(|member| member.plugin == plugin);
    Ok(member.ok_or(Error::NotFound)?.digest)
}

pub(crate) async fn set(
    Authenticated(account): Authenticated<Account>,
    Params(plugin): Params<String>,
    cloud: Inject<Cloud>,
    input: ValidRequest<AllowedInput>,
) -> Result<Redirect> {
    let (input, arrived) = input.into_parts();
    let operator = by::operator(&account, &arrived);
    let by = operator.by(&cloud);
    let kinds = gifts(&cloud)
        .reading_switch(&plugin)
        .await
        .map_err(refused)?
        .asks;
    if kinds.is_empty() {
        return Err(Error::NotFound.into());
    }
    let digest = live_digest(&cloud, &plugin).await?;
    let mut tx = cloud.base.begin();
    for kind in &kinds {
        let grant = ComponentGrant {
            plugin: &plugin,
            capability: READ_ALL,
            resource: Some(kind),
        };
        let change = if input.allowed {
            Change::Grant(grant, &digest)
        } else {
            Change::Revoke(grant)
        };
        acloud_apps::permit(&mut tx, DEFAULT_COMPONENT_SCOPE, change, &by)
            .await
            .map_err(views::component_failure)?;
    }
    if !input.allowed {
        drop_readings(tx.conn().await?, &plugin)
            .await
            .map_err(refused)?;
    }
    tx.commit().await?;
    Ok(Redirect::back())
}
