use std::time::Duration;

use acloud_core::capabilities::{CapabilityError, HookRefusal};
use acloud_core::plugins::DEFAULT_COMPONENT_SCOPE;
use acloud_core::secret::unix_now;
use axum::body::{Body, Bytes, to_bytes};
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};

use crate::http::Result;
use crate::http::handlers::admin_component_views::runtime_failure;
use crate::services::component_runtime::ComponentRuntime;

pub const MAX_BODY: usize = 1024 * 1024;
const PER_ADDRESS_AND_MINUTE: u32 = 600;
const BODY_WITHIN: Duration = Duration::from_secs(10);

fn answer(status: u16) -> Failure {
    Failure::from(laravel::abort(status))
}

fn failed(error: CapabilityError) -> Failure {
    tracing::warn!(%error, "a webhook could not be taken");
    answer(503)
}

async fn read_within(body: Body, within: Duration) -> std::result::Result<Bytes, u16> {
    match tokio::time::timeout(within, to_bytes(body, MAX_BODY)).await {
        Ok(Ok(bytes)) => Ok(bytes),
        Ok(Err(_)) => Err(413),
        Err(_) => Err(408),
    }
}

pub(crate) async fn receive(
    Params((plugin, key)): Params<(String, String)>,
    runtime: Inject<ComponentRuntime>,
    request: axum::extract::Request,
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
    let header = request
        .headers()
        .get(hook.header())
        .and_then(|value| value.to_str().ok())
        .map(str::to_owned);
    let body = read_within(request.into_body(), BODY_WITHIN)
        .await
        .map_err(answer)?;
    let taken = capabilities
        .accept_hook(&hook, header.as_deref(), &body, unix_now())
        .await
        .map_err(failed)?;
    match taken {
        Ok(()) => Ok(StatusCode::ACCEPTED),
        Err(HookRefusal::Signature) => Err(answer(401)),
        Err(HookRefusal::Full) => Err(answer(429)),
    }
}

#[cfg(test)]
mod tests {
    use std::convert::Infallible;

    use super::*;

    #[tokio::test]
    async fn a_body_that_trickles_in_is_cut_off() {
        let never = futures_util::stream::pending::<std::result::Result<Bytes, Infallible>>();

        let read = read_within(Body::from_stream(never), Duration::from_millis(20)).await;

        assert_eq!(read, Err(408));
    }
}
