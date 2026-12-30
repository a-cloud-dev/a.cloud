use laravel::prelude::Inject;

use crate::services::component_runtime::{Engine, RuntimeFailure};

pub async fn app_reading(runtime: Inject<Engine>) -> laravel::Result<()> {
    match runtime.watch_reading().await {
        Ok(())
        | Err(RuntimeFailure::NoApps | RuntimeFailure::NotServing | RuntimeFailure::Stopped) => {
            Ok(())
        }
        Err(error) => Err(laravel::Error::msg(error.to_string())),
    }
}
