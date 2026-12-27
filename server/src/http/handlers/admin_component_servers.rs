use acloud_platform::ApprovedServer;
use laravel::prelude::*;
use laravel::validation::ValidRequest;

use crate::http::Result;
use crate::http::handlers::admin_component_settings::refused;
use crate::http::handlers::admin_component_views::runtime_failure;
use crate::services::component_runtime::ComponentRuntime;
use crate::support::Account;
use crate::support::by;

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
    input: ValidRequest<ServerInput>,
) -> Result<Redirect> {
    let (input, arrived) = input.into_parts();
    let server = ApprovedServer {
        need: input.need,
        host: input.host.trim().to_lowercase(),
        port: i32::from(input.port),
        in_network: input.in_network,
        ca: input.ca.filter(|ca| !ca.trim().is_empty()),
    };
    let changes = runtime.changes(by::operator(&operator, &arrived)).await;
    changes
        .map_err(runtime_failure)?
        .approve_server(&plugin, &server)
        .await
        .map_err(refused)?;
    Ok(Redirect::back())
}

pub(crate) async fn allow(
    Authenticated(operator): Authenticated<Account>,
    Params(plugin): Params<String>,
    runtime: Inject<ComponentRuntime>,
    input: ValidRequest<ServerAt>,
) -> Result<Redirect> {
    let (input, arrived) = input.into_parts();
    let changes = runtime.changes(by::operator(&operator, &arrived)).await;
    changes
        .map_err(runtime_failure)?
        .allow_in_network(&plugin, (&input.host, i32::from(input.port)))
        .await
        .map_err(refused)?;
    Ok(Redirect::back())
}

pub(crate) async fn remove(
    Authenticated(operator): Authenticated<Account>,
    Params(plugin): Params<String>,
    runtime: Inject<ComponentRuntime>,
    input: ValidRequest<ServerAt>,
) -> Result<Redirect> {
    let (input, arrived) = input.into_parts();
    let changes = runtime.changes(by::operator(&operator, &arrived)).await;
    changes
        .map_err(runtime_failure)?
        .remove_server(&plugin, (&input.host, i32::from(input.port)))
        .await
        .map_err(refused)?;
    Ok(Redirect::back())
}
