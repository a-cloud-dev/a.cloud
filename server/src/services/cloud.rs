use std::io::Write;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use acloud_core::transfers::Transfers;
use acloud_core::{Cloud, CloudConfig as CoreConfig, most_connections, request_connections};
use acloud_embed::{EndpointSource, HttpEmbedder};
use acloud_files::blobs::Remote;
use acloud_mail::Relay;
use acloud_nextcloud::Previews;
use acloud_outbound::{Policy, Settings};
use acloud_plugins::RegistryClient;
use acloud_render::Thumbnails;
use acloud_runtime::ReadyApps;
use acloud_s3::{S3BlobStore, S3Limits};
use acloud_search::embeddings;
use laravel::config::database::Source;
use laravel::config::mail::{Mail, MailerConfig};
use laravel::container::Registrar;
use laravel::db::DatabaseManager;

use super::Accounts;
use super::client_previews::ClientPreviews;
use super::extract::Documents;
use super::relay::ThroughRelay;

use crate::config::{CloudConfig, ClusterConfig};
use crate::identity::vault;

pub const OWNER_CONNECTION: &str = "owner";
const SESSION_CONNECTIONS: u32 = 4;
const IDLE: Duration = Duration::from_secs(60);
const RELAY: &str = "relay";

pub fn register(app: &mut Registrar) {
    crate::identity::register(app);
    app.singleton(async |app| build_cloud(&app).await);
    app.singleton(async |app| {
        let url = url::Url::parse(&app.config().app.url).ok();
        let public_name = url.as_ref().and_then(url::Url::host_str);
        let public_name = public_name.map(|name| name.trim_matches(['[', ']']));
        Ok(acloud_platform::Outward::of_server(public_name))
    });
    app.singleton(async |app| {
        let outward = app.resolve::<acloud_platform::Outward>().await?;
        let access = app.resolve::<Cloud>().await?.access.clone();
        Ok(acloud_platform::Border::new(outward, access))
    });
    app.singleton(async |app| {
        let cloud = app.resolve::<Cloud>().await?;
        Ok(acloud_platform::LiveFeeds::new(&cloud))
    });
    app.singleton(async |app| {
        let config = app.config().section::<CloudConfig>();
        Ok(Thumbnails::new(config.data_dir.join("thumbnails")))
    });
    app.singleton_as(async |app| {
        let previews: Arc<dyn Previews> = Arc::new(ClientPreviews {
            cloud: app.resolve::<Cloud>().await?,
            thumbnails: app.resolve::<Thumbnails>().await?,
        });
        Ok(previews)
    });
    app.singleton(async |app| ready_apps(&app));
    app.singleton(async |app| relay(&app).await);
    app.mail().extend(RELAY, async |app, _mailer| {
        Ok(ThroughRelay(relay(&app).await?))
    });
    app.singleton(async |app| Ok(Accounts::new(app.resolve::<Cloud>().await?)));
    app.singleton(async |_| {
        registry_client().map_err(|error| laravel::Error::new(500, std::io::Error::other(error)))
    });
}

async fn relay(app: &laravel::container::Container) -> laravel::Result<Relay> {
    let cloud = app.resolve::<Cloud>().await?;
    Ok(relay_of(&cloud, &app.config().app.url))
}

pub fn relay_of(cloud: &Cloud, public_url: &str) -> Relay {
    Relay::new(cloud.base.clone(), public_url, vault::opened)
}

pub fn send_through_relay(mail: &mut Mail) {
    mail.add_mailer(RELAY, MailerConfig::custom(RELAY));
    RELAY.clone_into(&mut mail.default);
}

fn registry_client() -> Result<RegistryClient, String> {
    let of = |policy: Policy| {
        policy
            .client(Settings {
                agent: "a.cloud-store",
                timeout: Some(Duration::from_secs(20)),
                connect_timeout: Some(Duration::from_secs(10)),
                ..Settings::default()
            })
            .map_err(|error| error.to_string())
    };
    Ok(RegistryClient::new(
        of(Policy::chosen_by_an_administrator())?,
        of(Policy::public())?,
    ))
}

fn ready_apps(app: &laravel::container::Container) -> laravel::Result<ReadyApps> {
    let config = app.config().section::<CloudConfig>();
    let key = app
        .config()
        .app
        .key
        .as_deref()
        .ok_or_else(|| laravel::Error::msg("the application has no key"))?;
    let compiler =
        acloud_runtime::compiler_program().map_err(|error| laravel::Error::new(500, error))?;
    Ok(ReadyApps::new(
        config.data_dir.join("ready-apps"),
        key,
        compiler,
    ))
}

async fn build_cloud(app: &laravel::container::Container) -> laravel::Result<Cloud> {
    let config = app.config().section::<CloudConfig>();
    let cluster = app.config().section::<ClusterConfig>();
    let patience = if IS_SERVING.load(Ordering::SeqCst) {
        UNTIL_A_DEAD_SERVER_IS_KNOWN
    } else {
        Duration::ZERO
    };
    let wanted = (config.db_max_connections, SESSION_CONNECTIONS);
    let requests = request_connections(&config.database_url, wanted, patience).await?;
    if requests < config.db_max_connections {
        tracing::warn!(
            requests,
            wanted = config.db_max_connections,
            "the other servers leave fewer connections to PostgreSQL: raise PG_MAX_CONNECTIONS"
        );
    }
    let core = CoreConfig {
        database_url: config.database_url.clone(),
        data: config.data_dir.clone(),
        max_connections: requests,
        app_key: app
            .config()
            .app
            .key
            .clone()
            .ok_or_else(|| laravel::Error::msg("APP_KEY is missing"))?,
    };
    let remote_blobs = match cluster.s3_config() {
        Some(s3) => Some(Remote {
            store: Arc::new(S3BlobStore::new(s3, S3Limits::default())?),
            copy_bytes: cluster.s3_copy_bytes,
            part_bytes: cluster.s3_part_bytes,
            parts_at_once: cluster.s3_parts_at_once,
        }),
        None => None,
    };
    let mut cloud = open_with(core, remote_blobs, cluster.event_bus_url.clone()).await?;
    require_room(&cloud, requests).await?;
    use_server_login(app, &cloud).await?;
    super::seals::renew(&cloud, app.config()).await?;
    cloud.readers.use_reader(Arc::new(Documents));
    let remote = embedder(
        &cloud,
        config.embed_url.clone(),
        config.embed_api_key.clone(),
    );
    cloud.search.use_embedder(remote.clone());
    cloud.search.use_reranker(remote);
    cloud.transfers =
        Transfers::limited(config.transfers_per_account, config.transfers_per_address)
            .among(cloud.servers.clone());
    Ok(cloud)
}

const STORE_FILE: &str = "store.id";
const STORE_ID_LENGTH: usize = 24;

pub(crate) fn connections(cloud: &Cloud) -> usize {
    most_connections(
        cloud.db.options().get_max_connections(),
        SESSION_CONNECTIONS,
    )
}

static IS_SERVING: AtomicBool = AtomicBool::new(false);
const UNTIL_A_DEAD_SERVER_IS_KNOWN: Duration = Duration::from_secs(17);

pub(crate) fn wait_for_connections() {
    IS_SERVING.store(true, Ordering::SeqCst);
}

pub(crate) fn store_of(config: &laravel::config::Config) -> laravel::Result<String> {
    if let Some(s3) = config.section::<ClusterConfig>().s3_config() {
        return Ok(format!("s3:{}/{}", s3.bucket, s3.prefix));
    }
    let file = config.section::<CloudConfig>().data_dir.join(STORE_FILE);
    let fresh = laravel::str::random(STORE_ID_LENGTH);
    let made = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&file)
        .and_then(|mut new| new.write_all(fresh.as_bytes()));
    if let Err(error) = made
        && error.kind() != std::io::ErrorKind::AlreadyExists
    {
        return Err(error.into());
    }
    Ok(format!("local:{}", std::fs::read_to_string(&file)?.trim()))
}

async fn require_room(cloud: &Cloud, requests: u32) -> laravel::Result<()> {
    let accepted = cloud.accepted_connections().await?;
    match too_little_room(accepted, most_connections(requests, SESSION_CONNECTIONS)) {
        Some(reason) => Err(laravel::Error::msg(reason)),
        None => Ok(()),
    }
}

fn too_little_room(accepted: usize, needed: usize) -> Option<String> {
    (needed > accepted).then(|| {
        format!(
            "PostgreSQL accepts {accepted} connections, but this server opens up to {needed}: \
             raise max_connections of PostgreSQL (PG_MAX_CONNECTIONS) or lower DB_MAX_CONNECTIONS"
        )
    })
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
    let base = cloud.base.clone();
    let source: EndpointSource = Arc::new(move || {
        let base = base.clone();
        Box::pin(async move { embeddings(&mut *base.connection().await?).await })
    });
    Arc::new(HttpEmbedder::new(source, url, key))
}

pub async fn open(config: CoreConfig) -> laravel::Result<Cloud> {
    open_with(config, None, None).await
}

pub async fn open_with(
    config: CoreConfig,
    remote_blobs: Option<Remote>,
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

#[cfg(test)]
mod tests {
    use super::*;

    const USUAL_REQUESTS: u32 = 12;
    const OPERATIONS: &str = include_str!("../../../docs/services.md");

    #[test]
    fn a_server_that_cannot_fit_says_what_to_change() {
        assert_eq!(too_little_room(31, 31), None);
        let reason = too_little_room(30, 31).unwrap();
        for part in ["30", "31", "PG_MAX_CONNECTIONS", "DB_MAX_CONNECTIONS"] {
            assert!(reason.contains(part), "{reason}");
        }
    }

    #[test]
    fn the_operations_page_names_the_sum_of_all_pools() {
        let sum = most_connections(USUAL_REQUESTS, SESSION_CONNECTIONS);
        assert!(OPERATIONS.contains(&format!("| Requests and jobs | {USUAL_REQUESTS} (")));
        assert!(OPERATIONS.contains(&format!("| **{sum}** |")), "{sum}");
    }
}
