use acloud_api::{ReadingAnswer, ReadingRequest, ReadingStateView, ReadingView};
use acloud_core::Cloud;
use acloud_platform::{Giving, ReadingState};
use axum::Extension;
use axum::http::HeaderMap;
use laravel::prelude::*;
use laravel::validation::ValidRequest;

use crate::http::Result;
use crate::http::handlers::plugin_api::{caller, refuse_other_sites};
use crate::http::handlers::plugin_choices::{gifts, refused};
use crate::http::middleware::zone::ResolvedZone;
use crate::support::{Account, by};

#[laravel::input]
#[validate(authenticated)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Choice {
    allow: bool,
    kinds: Vec<String>,
    with_shared: bool,
}

const fn state_view(state: ReadingState) -> ReadingStateView {
    match state {
        ReadingState::NotAsked => ReadingStateView::NotAsked,
        ReadingState::Refused => ReadingStateView::Refused,
        ReadingState::Given => ReadingStateView::Given,
        ReadingState::SwitchedOff => ReadingStateView::SwitchedOff,
    }
}

pub(crate) async fn show(
    Authenticated(account): Authenticated<Account>,
    Extension(zone): Extension<ResolvedZone>,
    Params(plugin): Params<String>,
    cloud: Inject<Cloud>,
) -> Result<Json<ReadingView>> {
    let caller = caller(&account, &zone);
    let giving = Giving {
        scope: caller.scope.as_str(),
        tenant: caller.tenant.as_str(),
        plugin: &plugin,
        person: account.user.id,
    };
    let gifts = gifts(&cloud);
    let reading = gifts.reading_of(giving).await.map_err(refused)?;
    let why = gifts
        .reading_why(&plugin, &account.user.language)
        .await
        .map_err(refused)?;
    let in_agent_keys = cloud.agents.has_app(account.user.id, &plugin).await?;
    Ok(Json(ReadingView {
        state: state_view(reading.state),
        kinds: reading.kinds,
        asks: reading.asks,
        with_shared: reading.with_shared,
        why,
        in_agent_keys,
    }))
}

pub(crate) async fn choose(
    Authenticated(account): Authenticated<Account>,
    Extension(zone): Extension<ResolvedZone>,
    Params(plugin): Params<String>,
    headers: HeaderMap,
    cloud: Inject<Cloud>,
    input: ValidRequest<Choice>,
) -> Result<Json<ReadingAnswer>> {
    refuse_other_sites(&headers)?;
    let (input, arrived) = input.into_parts();
    let client = by::client(&arrived);
    let input = ReadingRequest {
        allow: input.allow,
        kinds: input.kinds,
        with_shared: input.with_shared,
    };
    let caller = caller(&account, &zone);
    let giving = Giving {
        scope: caller.scope.as_str(),
        tenant: caller.tenant.as_str(),
        plugin: &plugin,
        person: account.user.id,
    };
    let gifts = gifts(&cloud);
    let left_agents = if input.allow {
        gifts
            .allow_reading(giving, &client, input.kinds, input.with_shared)
            .await
            .map_err(refused)?
    } else {
        gifts
            .refuse_reading(giving, &client)
            .await
            .map_err(refused)?;
        0
    };
    Ok(Json(ReadingAnswer { left_agents }))
}

pub(crate) async fn destroy(
    Authenticated(account): Authenticated<Account>,
    Extension(zone): Extension<ResolvedZone>,
    Params(plugin): Params<String>,
    cloud: Inject<Cloud>,
    request: Request,
) -> Result<Redirect> {
    let caller = caller(&account, &zone);
    let giving = Giving {
        scope: caller.scope.as_str(),
        tenant: caller.tenant.as_str(),
        plugin: &plugin,
        person: account.user.id,
    };
    let client = by::client(&request);
    gifts(&cloud)
        .take_reading_back(giving, &client)
        .await
        .map_err(refused)?;
    Ok(Redirect::back())
}
