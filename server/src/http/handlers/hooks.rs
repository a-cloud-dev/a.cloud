use acloud_base::secret::unix_now;
use acloud_core::capabilities::CapabilityError;
use acloud_core::plugins::DEFAULT_COMPONENT_SCOPE;
use acloud_platform::HookRefusal;
use axum::body::to_bytes;
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};

use crate::http::handlers::admin_component_views::runtime_failure;
use crate::http::middleware::zone;
use crate::http::{Failure, Result};
use crate::services::component_runtime::ComponentRuntime;

pub const MAX_BODY: usize = 1024 * 1024;
const PER_HOOK_AND_MINUTE: u32 = 600;
const WRONG_PER_HOOK_AND_MINUTE: u32 = 30;

fn answer(status: u16) -> Failure {
    Failure::from(laravel::abort(status))
}

fn failed(error: CapabilityError) -> Failure {
    tracing::warn!(%error, "a webhook could not be taken");
    answer(503)
}

async fn within(bucket: String, per_minute: u32) -> Result<()> {
    let limit = Limit::per_minute(per_minute);
    match rate_limit::attempt(&bucket, limit).await? {
        Ok(_) => Ok(()),
        Err(_) => Err(answer(429)),
    }
}

pub(crate) async fn receive(
    Params((plugin, key)): Params<(String, String)>,
    runtime: Inject<ComponentRuntime>,
    raw: axum::extract::Request,
) -> Result<StatusCode> {
    let flight = runtime.flight().await.map_err(runtime_failure)?;
    let capabilities = flight.capabilities();
    let hook = capabilities
        .webhooks
        .find(DEFAULT_COMPONENT_SCOPE, &plugin, &key)
        .await
        .map_err(failed)?
        .ok_or_else(|| answer(404))?;
    let request = Request::from_http(raw);
    if zone::is_restricted(&request, &plugin).await? {
        return Err(answer(404));
    }
    let header = request.header(hook.header()).map(str::to_owned);
    let body = to_bytes(request.into_http().into_body(), MAX_BODY)
        .await
        .map_err(|_| answer(413))?;
    let report = capabilities
        .webhooks
        .verify(&hook, header.as_deref(), &body, unix_now())
        .map_err(failed)?;
    let Some(report) = report else {
        within(
            format!("hook-wrong:{plugin}:{key}"),
            WRONG_PER_HOOK_AND_MINUTE,
        )
        .await?;
        return Err(answer(401));
    };
    within(format!("hook:{plugin}:{key}"), PER_HOOK_AND_MINUTE).await?;
    match capabilities
        .webhooks
        .accept(&hook, report)
        .await
        .map_err(failed)?
    {
        Ok(()) => Ok(StatusCode::ACCEPTED),
        Err(HookRefusal::Gone) => Err(answer(404)),
        Err(HookRefusal::Full) => Err(answer(429)),
    }
}
