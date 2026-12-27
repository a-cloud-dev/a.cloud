use laravel::prelude::Inject;

use crate::services::component_runtime::{Engine, RuntimeFailure};

pub async fn plugin_work(runtime: Inject<Engine>) -> laravel::Result<()> {
    match runtime.deliver_work().await {
        Ok(())
        | Err(RuntimeFailure::NoApps | RuntimeFailure::NotServing | RuntimeFailure::Stopped) => {
            Ok(())
        }
        Err(error) => Err(laravel::Error::msg(error.to_string())),
    }
}
