use std::sync::Arc;
use std::time::Duration;

use acloud_core::transfers::Transfers;
use acloud_core::{Cloud, CloudConfig as CoreConfig, RemoteBlobStore};
use acloud_embed::{EndpointSource, HttpEmbedder};
use acloud_plugins::RegistryClient;
use laravel::config::database::Source;
use laravel::container::Registrar;
use laravel::db::DatabaseManager;

use super::extract::Extract;
use super::{Accounts, Avatars, Thumbnails};
use acloud_mail::submission::Submission;

use crate::config::{CloudConfig, ClusterConfig, MailConfig};
use crate::http::guards::AppPasswords;
use crate::identity::ssrf::NetworkPolicy;

pub const OWNER_CONNECTION: &str = "owner";
const SESSION_CONNECTIONS: u32 = 4;
const IDLE: Duration = Duration::from_secs(60);

pub fn register(app: &mut Registrar) {
    crate::identity::register(app);
    app.singleton(async |app| build_cloud(&app).await);
    app.singleton(async |_| Ok(Avatars::new()));
    app.singleton(async |app| {
        let url = url::Url::parse(&app.config().app.url).ok();
        let public_name = url.as_ref().and_then(url::Url::host_str);
        let public_name = public_name.map(|name| name.trim_matches(['[', ']']));
        Ok(acloud_platform::Outward::of_server(public_name))
    });
    app.singleton(async |app| {
        let config = app.config().section::<CloudConfig>();
        Ok(Thumbnails::new(config.data_dir.join("thumbnails")))
    });
    app.singleton(async |app| {
        let config = acloud_matrix::MatrixConfig {
            public_url: app.config().app.url.clone(),
            rtc_focus_url: None,
            push_allow_local: false,
            thumbnailer: None,
        };
        Ok(acloud_matrix::Matrix::new(
            (*app.resolve::<Cloud>().await?).clone(),
            config,
        ))
    });
    app.singleton(async |app| {
        let settings = app.config().section::<MailConfig>();
        let keys: acloud_mail::smtp::KeyOpener =
            std::sync::Arc::new(|sealed| crate::identity::vault::open(sealed).ok());
        Ok(Submission::new(
            (*app.resolve::<Cloud>().await?).clone(),
            &settings.hostname,
            keys,
            settings.messages_per_hour,
            settings.recipients_per_hour,
        ))
    });
    app.singleton(async |app| Ok(Accounts::new(app.resolve::<Cloud>().await?)));
    app.singleton(async |app| Ok(AppPasswords::new(app.resolve::<Cloud>().await?)));
    app.singleton(async |_| {
        registry_client().map_err(|error| laravel::Error::new(500, std::io::Error::other(error)))
    });
}

fn registry_client() -> Result<RegistryClient, String> {
    let of = |allow_private| {
        NetworkPolicy { allow_private }.reqwest_client("a.cloud-store", Duration::from_secs(20))
    };
    let is_public = |url: &str| {
        let strict = NetworkPolicy {
            allow_private: false,
        };
        strict.check_url(url).is_ok()
    };
    Ok(RegistryClient::new(of(true)?, of(false)?, is_public))
}

async fn build_cloud(app: &laravel::container::Container) -> laravel::Result<Cloud> {
    let config = app.config().section::<CloudConfig>();
    let cluster = app.config().section::<ClusterConfig>();
    let core = CoreConfig {
        database_url: config.database_url.clone(),
        data: config.data_dir.clone(),
        max_connections: config.db_max_connections,
        app_key: app
            .config()
            .app
            .key
            .clone()
            .ok_or_else(|| laravel::Error::msg("APP_KEY is missing"))?,
    };
    let remote_blobs: Option<Arc<dyn RemoteBlobStore>> = match cluster.s3_config() {
        Some(s3) => Some(Arc::new(super::s3::S3BlobStore::new(s3)?)),
        None => None,
    };
    let mut cloud = open_with(core, remote_blobs, cluster.event_bus_url.clone()).await?;
    use_server_login(app, &cloud).await?;
    cloud.search.set_extractor(Arc::new(Extract));
    let remote = embedder(
        &cloud,
        config.embed_url.clone(),
        config.embed_api_key.clone(),
    );
    cloud.search.set_embedder(remote.clone());
    cloud.search.set_reranker(remote);
    cloud.transfers =
        Transfers::limited(config.transfers_per_account, config.transfers_per_address);
    Ok(cloud)
}

async fn use_server_login(
    app: &laravel::container::Container,
    cloud: &Cloud,
) -> laravel::Result<()> {
    let databases = app.resolve::<DatabaseManager>().await?;
    let default = databases.default_connection_name();
    let mut owner = databases.configuration(&default)?;
    owner.max_connections = 1;
    owner.idle_timeout = Some(IDLE.into());
    let mut server = owner.clone();
    server.max_connections = SESSION_CONNECTIONS;
    if let Some(url) = cloud.server_database_url() {
        server.source = Source::Url(url);
    }
    databases.add_connection(default, server);
    databases.add_connection(OWNER_CONNECTION, owner);
    Ok(())
}

fn embedder(cloud: &Cloud, url: Option<String>, key: Option<String>) -> Arc<HttpEmbedder> {
    let search = cloud.search.clone();
    let source: EndpointSource = Arc::new(move || {
        let search = search.clone();
        Box::pin(async move { search.embedding_settings().await })
    });
    Arc::new(HttpEmbedder::new(source, url, key))
}

pub async fn open(config: CoreConfig) -> laravel::Result<Cloud> {
    open_with(config, None, None).await
}

pub async fn open_with(
    config: CoreConfig,
    remote_blobs: Option<Arc<dyn RemoteBlobStore>>,
    event_bus_url: Option<String>,
) -> laravel::Result<Cloud> {
    let runtime = tokio::runtime::Handle::current();
    let opened = tokio::task::spawn_blocking(move || {
        runtime.block_on(Cloud::open_with(
            &config,
            remote_blobs,
            event_bus_url.as_deref(),
        ))
    })
    .await
    .map_err(laravel::Error::from)?;

    Ok(opened?)
}
