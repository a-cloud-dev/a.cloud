use laravel::prelude::*;

use crate::http::Result;
use crate::http::handlers::admin_component_settings::refused;
use crate::http::handlers::admin_component_views::runtime_failure;
use crate::services::component_runtime::ComponentRuntime;
use crate::support::Account;
use crate::support::by::{self, Operator};

pub(crate) async fn delete(
    runtime: &ComponentRuntime,
    plugin: &str,
    operator: &Operator,
) -> Result<()> {
    let flight = runtime.flight().await.map_err(runtime_failure)?;
    flight
        .delete_app_data(plugin, operator)
        .await
        .map_err(refused)
}

pub(crate) async fn delete_left(
    Authenticated(account): Authenticated<Account>,
    Params(plugin): Params<String>,
    runtime: Inject<ComponentRuntime>,
    arrived: Request,
) -> Result<Redirect> {
    delete(&runtime, &plugin, &by::operator(&account, &arrived)).await?;
    Ok(Redirect::back())
}
