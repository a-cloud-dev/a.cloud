use acloud_core::capabilities::{CapabilityError, HookRefusal};
use acloud_core::plugins::DEFAULT_COMPONENT_SCOPE;
use acloud_core::secret::unix_now;
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};

use crate::http::handlers::admin_component_views::runtime_failure;
use crate::http::{Failure, Result};
use crate::services::component_runtime::ComponentRuntime;

pub const MAX_BODY: usize = 1024 * 1024;
const PER_ADDRESS_AND_MINUTE: u32 = 600;

fn answer(status: u16) -> Failure {
    Failure::from(laravel::abort(status))
}

fn failed(error: CapabilityError) -> Failure {
    tracing::warn!(%error, "a webhook could not be taken");
    answer(503)
}

pub(crate) async fn receive(
    Params((plugin, key)): Params<(String, String)>,
    runtime: Inject<ComponentRuntime>,
    request: Request,
) -> Result<StatusCode> {
    let flight = runtime.flight().await.map_err(runtime_failure)?;
    let capabilities = flight.capabilities();
    let hook = capabilities
        .hook_at(DEFAULT_COMPONENT_SCOPE, &plugin, &key)
        .await
        .map_err(failed)?
        .ok_or_else(|| answer(404))?;
    let limit = Limit::per_minute(PER_ADDRESS_AND_MINUTE);
    if rate_limit::attempt(&format!("hook:{plugin}:{key}"), limit)
        .await?
        .is_err()
    {
        return Err(answer(429));
    }
    let body = request.content().ok_or_else(|| answer(415))?;
    let header = request.header(hook.header());
    let taken = capabilities
        .accept_hook(&hook, header, body, unix_now())
        .await
        .map_err(failed)?;
    match taken {
        Ok(()) => Ok(StatusCode::ACCEPTED),
        Err(HookRefusal::Signature) => Err(answer(401)),
        Err(HookRefusal::Full) => Err(answer(429)),
    }
}
