use acloud_core::testing::committed;
use std::future::Future;

use acloud_apps::{ComponentArtifact, ComponentStaging, PluginRegistry};
use acloud_core::Cloud;
use acloud_core::iam::By;
use acloud_plugins::RegistryPackageEntry;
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

pub fn configure_with_component_runtime() -> ApplicationBuilder {
    configure().booted(|container| async move {
        let cloud = container.resolve::<acloud_core::Cloud>().await?;
        let border = container.resolve::<acloud_platform::Border>().await?;
        let live = container.resolve::<acloud_platform::LiveFeeds>().await?;
        let ready = container.resolve::<acloud_runtime::ReadyApps>().await?;
        container
            .resolve::<crate::services::component_runtime::ComponentRuntime>()
            .await?
            .start(
                (*cloud).clone(),
                (*live).clone(),
                (*border).clone(),
                (*ready).clone(),
            )
            .await
    })
}

pub async fn keep_plugin_parts(app: &Application) {
    app.resolve::<crate::services::component_runtime::ComponentRuntime>()
        .await
        .keep_parts(app)
        .await;
}

pub async fn stop_component_runtime(app: &Application) -> laravel::Result<()> {
    app.resolve::<crate::services::component_runtime::ComponentRuntime>()
        .await
        .stop()
        .await
}

pub async fn serve_with_component_runtime<T>(
    app: &Application,
    serve_and_drain: impl Future<Output = laravel::Result<T>>,
) -> laravel::Result<T> {
    app.boot().await?;
    app.resolve::<crate::services::component_runtime::ComponentRuntime>()
        .await
        .run(app, serve_and_drain)
        .await
}

pub async fn stage_component(
    app: &Application,
    registry: &PluginRegistry,
    entry: &RegistryPackageEntry,
    bytes: Vec<u8>,
) -> Result<(), String> {
    let cloud = app.resolve::<Cloud>().await;
    let authority = registry.public_key_ed25519.to_ascii_lowercase();
    let package = crate::services::store::package::admit(bytes, entry, authority)
        .await
        .map_err(|error| error.to_string())?;
    let component = package.component;
    let (imports, exports) = component.interfaces?;
    let code = Ok::<_, std::io::Error>(component.code);
    let stored = cloud
        .blobs
        .store(futures_util::stream::iter([code]), None, ())
        .await
        .map_err(|error| error.to_string())?
        .0;
    let manifest = serde_json::to_value(&package.manifest).map_err(|e| e.to_string())?;
    let staging = ComponentStaging {
        artifact: ComponentArtifact {
            plugin_id: &package.manifest.id,
            version: &package.manifest.version,
            digest: &component.digest,
            blob_hash: &stored.hash,
            authority: &component.authority,
        },
        manifest: &manifest,
        imports: &imports,
        exports: &exports,
        migrations: &component.migrations,
        registry_id: Some(&registry.id),
    };
    committed(&cloud, async |tx| {
        acloud_apps::stage(tx, &staging, &By::System("test"))
            .await
            .map(drop)
    })
    .await
    .map_err(|error| error.to_string())
}

pub use crate::http::server::agent_router;

pub async fn seats_in_use(app: &Application) -> impl AsyncFn() -> usize + use<> {
    let runtime = app
        .resolve::<crate::services::component_runtime::ComponentRuntime>()
        .await;
    async move || runtime.seats_in_use().await
}

pub async fn every_free_seat(
    app: &Application,
) -> impl AsyncFn() -> Option<tokio::sync::OwnedSemaphorePermit> + use<> {
    let runtime = app
        .resolve::<crate::services::component_runtime::ComponentRuntime>()
        .await;
    async move || runtime.every_free_seat().await
}
