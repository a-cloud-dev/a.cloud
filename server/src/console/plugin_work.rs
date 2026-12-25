use laravel::prelude::Inject;

use crate::services::component_runtime::{ComponentRuntime, RuntimeFailure};

pub async fn plugin_work(runtime: Inject<ComponentRuntime>) -> laravel::Result<()> {
    let outcome = match runtime.flight().await {
        Ok(flight) => flight.deliver_work().await,
        Err(error) => Err(error),
    };
    match outcome {
        Ok(())
        | Err(RuntimeFailure::NoApps | RuntimeFailure::NotServing | RuntimeFailure::Stopped) => {
            Ok(())
        }
        Err(error) => Err(laravel::Error::msg(error.to_string())),
    }
}
