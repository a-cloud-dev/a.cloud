use acloud_core::capabilities::ApprovedServer;
use laravel::prelude::*;
use laravel::validation::Valid;

use crate::http::Result;
use crate::http::handlers::admin_component_settings::refused;
use crate::http::handlers::admin_component_views::runtime_failure;
use crate::services::component_runtime::ComponentRuntime;
use crate::support::Account;

#[laravel::input]
#[validate(authenticated)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ServerInput {
    #[validate(required)]
    need: String,
    #[validate(required)]
    host: String,
    port: u16,
    in_network: bool,
    #[serde(default)]
    ca: Option<String>,
}

#[laravel::input]
#[validate(authenticated)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ServerAt {
    #[validate(required)]
    host: String,
    port: u16,
}

pub(crate) async fn approve(
    Authenticated(operator): Authenticated<Account>,
    Params(plugin): Params<String>,
    runtime: Inject<ComponentRuntime>,
    Valid(input): Valid<ServerInput>,
) -> Result<Redirect> {
    let server = ApprovedServer {
        need: input.need,
        host: input.host.trim().to_lowercase(),
        port: i32::from(input.port),
        in_network: input.in_network,
        ca: input.ca.filter(|ca| !ca.trim().is_empty()),
    };
    let flight = runtime.flight().await.map_err(runtime_failure)?;
    flight
        .approve_server(&plugin, &server, operator.user.id)
        .await
        .map_err(refused)?;
    Ok(Redirect::back())
}

pub(crate) async fn allow(
    Authenticated(operator): Authenticated<Account>,
    Params(plugin): Params<String>,
    runtime: Inject<ComponentRuntime>,
    Valid(input): Valid<ServerAt>,
) -> Result<Redirect> {
    let flight = runtime.flight().await.map_err(runtime_failure)?;
    flight
        .allow_in_network(
            &plugin,
            (&input.host, i32::from(input.port)),
            operator.user.id,
        )
        .await
        .map_err(refused)?;
    Ok(Redirect::back())
}

pub(crate) async fn remove(
    Authenticated(operator): Authenticated<Account>,
    Params(plugin): Params<String>,
    runtime: Inject<ComponentRuntime>,
    Valid(input): Valid<ServerAt>,
) -> Result<Redirect> {
    let flight = runtime.flight().await.map_err(runtime_failure)?;
    flight
        .remove_server(
            &plugin,
            (&input.host, i32::from(input.port)),
            operator.user.id,
        )
        .await
        .map_err(refused)?;
    Ok(Redirect::back())
}
