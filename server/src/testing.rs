use acloud_core::testing::committed;
use std::future::Future;

use acloud_apps::{
    Code, ComponentArtifact, ComponentStaging, DEFAULT_COMPONENT_SCOPE, Install, PluginRegistry,
};
use acloud_catalog::{Package, admit};
use acloud_core::Cloud;
use acloud_core::iam::{By, Client};
use acloud_plugins::RegistryPackageEntry;
use laravel::Application;
use laravel::foundation::ApplicationBuilder;

use crate::services::catalog::HOST;
use crate::services::component_runtime::{self, Engine};
use crate::support::by::Operator;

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
        let host = container.resolve::<acloud_platform::Host>().await?;
        let border = container.resolve::<acloud_platform::Border>().await?;
        let live = container.resolve::<acloud_platform::LiveFeeds>().await?;
        let ready = container.resolve::<acloud_runtime::ReadyApps>().await?;
        container
            .resolve::<Engine>()
            .await?
            .start(
                (*cloud).clone(),
                (*host).clone(),
                (*live).clone(),
                (*border).clone(),
                (*ready).clone(),
            )
            .await
            .map_err(component_runtime::framework)
    })
}

pub async fn leave_the_others(cloud: &Cloud) {
    crate::console::running::leave(cloud).await;
}

pub async fn keep_plugin_parts(app: &Application) {
    component_runtime::keep_parts(app).await;
}

pub async fn stop_component_runtime(app: &Application) -> laravel::Result<()> {
    component_runtime::stop(app).await
}

pub async fn serve_with_component_runtime<T>(
    app: &Application,
    serve_and_drain: impl Future<Output = laravel::Result<T>>,
) -> laravel::Result<T> {
    app.boot().await?;
    component_runtime::run(app, serve_and_drain).await
}

async fn admitted(
    registry: &PluginRegistry,
    entry: &RegistryPackageEntry,
    bytes: Vec<u8>,
) -> Result<Package, String> {
    let authority = registry.public_key_ed25519.to_ascii_lowercase();
    admit(&HOST, bytes, entry, authority)
        .await
        .map_err(|error| error.to_string())
}

pub async fn install_component(
    app: &Application,
    person: i64,
    registry: &PluginRegistry,
    entry: &RegistryPackageEntry,
    bytes: Vec<u8>,
) -> Result<(), String> {
    let cloud = app.resolve::<Cloud>().await;
    let Package {
        manifest,
        component,
    } = admitted(registry, entry, bytes).await?;
    let (imports, exports) = component.interfaces?;
    let mut c = cloud.connection().await.map_err(|e| e.to_string())?;
    let standing = acloud_apps::standing(&mut c, DEFAULT_COMPONENT_SCOPE).await;
    drop(c);
    let install = Install {
        manifest: serde_json::to_value(&manifest).map_err(|e| e.to_string())?,
        plugin: manifest.id,
        version: manifest.version,
        is_in_development: false,
        digest: component.digest,
        authority: component.authority,
        author: component.author,
        imports,
        exports,
        source: Some(registry.id.clone()),
        permissions: Vec::new(),
        connections: Vec::new(),
        artwork: None,
        page: component.page,
        page_files: component.page_files,
        package_files: component.package_files,
        subscriptions: None,
        revision: standing.map_err(|e| e.to_string())?.revision,
        migrations: component.migrations,
        code: Code::New(component.code),
    };
    let operator = Operator::new(person, Client::default());
    let runtime = app.resolve::<Engine>().await;
    let changes = runtime.changes(operator).await.map_err(|e| e.to_string())?;
    let installed = app
        .scope(async || changes.install(install, true).await)
        .await;
    installed.map(drop).map_err(|error| error.to_string())
}

pub async fn stage_component(
    app: &Application,
    registry: &PluginRegistry,
    entry: &RegistryPackageEntry,
    bytes: Vec<u8>,
) -> Result<(), String> {
    let cloud = app.resolve::<Cloud>().await;
    let package = admitted(registry, entry, bytes).await?;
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
        files: &[],
        registry_id: Some(&registry.id),
        author: component.author.as_ref(),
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
    let runtime = app.resolve::<Engine>().await;
    async move || runtime.seats_in_use().await
}

pub async fn every_free_seat(
    app: &Application,
) -> impl AsyncFn() -> Option<tokio::sync::OwnedSemaphorePermit> + use<> {
    let runtime = app.resolve::<Engine>().await;
    async move || runtime.every_free_seat().await
}
