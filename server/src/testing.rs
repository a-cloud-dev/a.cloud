use laravel::Application;
use laravel::foundation::ApplicationBuilder;

pub fn create() -> Application {
    configure().create()
}

pub fn configure() -> ApplicationBuilder {
    let data_dir = std::env::temp_dir().join(format!("acloud-test-{}", laravel::str::random(16)));
    crate::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([
            ("APP_ENV", "testing"),
            ("APP_DEBUG", "true"),
            ("APP_URL", "http://localhost"),
            ("CACHE_STORE", "memory"),
            ("SESSION_DRIVER", "memory"),
            ("INERTIA_SSR", "false"),
            ("TRUSTED_PROXIES", "10.0.0.0/8"),
            ("DATA_DIR", data_dir.to_string_lossy().as_ref()),
        ])
}

#[cfg(feature = "component-runtime")]
pub fn configure_with_component_runtime() -> ApplicationBuilder {
    configure().booted(|container| async move {
        container
            .resolve::<crate::services::component_runtime::ComponentRuntime>()
            .await?
            .start()
            .await
    })
}

#[cfg(feature = "component-runtime")]
pub async fn stop_component_runtime(app: &Application) -> laravel::Result<()> {
    app.resolve::<crate::services::component_runtime::ComponentRuntime>()
        .await
        .stop()
        .await
}
