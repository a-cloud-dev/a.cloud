pub mod access;
pub mod agents;
mod attempts;
pub use attempts::address_key;
pub mod backup;
mod batches;
mod blobs;
pub mod calendar;
pub mod capabilities;
pub mod chat;
mod client_body;
pub use client_body::{BrokenBody, client_body};
pub mod collections;
mod error;
pub mod events;
pub mod files;
pub mod groups;
pub mod health;
pub mod hidden;
pub mod home;
pub mod iam;
pub mod identity;
pub mod instance;
pub mod jobs;
pub mod locks;
pub mod mail;
pub mod net;
mod node_events;
pub mod notifications;
mod passwords;
mod pipeline;
pub mod plugins;
mod pools;
pub mod transfers;
pub use pipeline::{BlobStream, Tap};
pub mod profile;
pub mod properties;
pub mod search;
pub mod secret;
pub mod security_overview;
mod server_login;
pub mod settings;
pub mod shares;
pub mod storage_summary;
pub mod teams;
#[cfg(feature = "testing")]
pub mod testing;
pub mod throttle;
pub mod tokens;
mod transactions;
pub mod uploads;
pub mod users;

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use sqlx::postgres::PgPoolOptions;
use sqlx::{Connection, PgConnection, PgPool};

pub use blobs::{BlobBackend, Blobs, RemoteBlobStore, S3Config, StoredBlob};
pub use error::{Error, Result};
pub use server_login::ServerLogin;

pub use events::{
    CHANNEL_ACCESS_CHANGED, CHANNEL_PLUGINS_CHANGED, CHANNEL_SUITE_EVENTS, EventBus, EventEnvelope,
};

use properties::Properties;

use agents::Agents;
use backup::Backups;
use calendar::Calendars;
use chat::Chat;
use collections::Collections;
use files::Files;
use groups::Groups;
use iam::Iam;
use identity::Audit;
use identity::Identity;
use jobs::Jobs;
use locks::Locks;
use mail::Mail;
use settings::Settings;
use shares::Shares;
use teams::Teams;
use tokens::Tokens;
use uploads::Uploads;
use users::Users;

const ACQUIRE_TIMEOUT: Duration = Duration::from_secs(10);
const OWNER_CONNECTIONS: u32 = 2;
const NO_SERVER_LOGIN: &str = "the login in DATABASE_URL may not create logins: \
    plugins cannot store data, see the health page of the administration";
const IDLE: Duration = Duration::from_secs(60);
const SESSION_LIMITS: &str = "SELECT set_config('statement_timeout', '30s', false),
    set_config('lock_timeout', '15s', false)";

#[derive(Clone)]
pub struct Cloud {
    pub access: access::Access,
    pub agents: Agents,
    pub backups: Backups,
    pub blobs: Arc<Blobs>,
    pub calendars: Calendars,
    pub chat: Chat,
    pub collections: Collections,
    pub events: EventBus,
    pub files: Files,
    pub groups: Groups,
    pub home: home::Home,
    pub iam: Iam,
    pub identity: Identity,
    pub instance: instance::Instance,
    pub profiles: profile::Profiles,
    pub jobs: Jobs,
    pub locks: Locks,
    pub mail: Mail,
    pub notifications: notifications::Notifications,
    pub plugin_changes: capabilities::PluginChanges,
    pub live_rooms: capabilities::LiveRooms,
    pub plugins: plugins::Plugins,
    pub properties: Properties,
    pub search: search::Search,
    pub settings: Settings,
    pub shares: Shares,
    pub teams: Teams,
    pub tokens: Tokens,
    pub transfers: transfers::Transfers,
    pub uploads: Uploads,
    pub users: Users,
    pub db: PgPool,
    pub owner: PgPool,
    server_login: Option<ServerLogin>,
}

#[derive(Clone)]
pub struct CloudConfig {
    pub database_url: String,
    pub data: PathBuf,
    pub max_connections: u32,
    pub app_key: String,
}

impl Cloud {
    pub async fn open(config: &CloudConfig) -> Result<Self> {
        Self::open_with(config, None, None).await
    }

    pub async fn open_with(
        config: &CloudConfig,
        remote_blobs: Option<Arc<dyn RemoteBlobStore>>,
        event_bus_url: Option<&str>,
    ) -> Result<Self> {
        let login = ServerLogin::derive(&config.database_url, &config.app_key)?;
        let mut migrating = PgConnection::connect(&config.database_url).await?;
        sqlx::migrate!().run(&mut migrating).await?;
        let login = login.admit(&mut migrating).await?.then_some(login);
        if login.is_none() {
            tracing::warn!(NO_SERVER_LOGIN);
        }
        migrating.close().await?;
        let db = pool(config.max_connections)
            .connect_with(match &login {
                Some(login) => login.options(),
                None => config.database_url.parse()?,
            })
            .await?;
        let owner = pool(OWNER_CONNECTIONS).connect_lazy(&config.database_url)?;
        let mut cloud = Self::with_options(db, &config.data, remote_blobs, event_bus_url)?;
        cloud.backups = Backups::new(owner.clone(), cloud.blobs.clone(), config.data.clone());
        cloud.owner = owner;
        cloud.server_login = login;
        security_overview::load_password_policy(&cloud.settings).await?;
        cloud.access.spawn_invalidation_listener();
        Ok(cloud)
    }

    pub async fn admit_server(&self) -> Result<()> {
        let Some(login) = &self.server_login else {
            return Ok(());
        };
        let mut owner = self.owner.acquire().await?;
        login.admit(&mut owner).await?;
        Ok(())
    }

    pub fn server_database_url(&self) -> Option<String> {
        self.server_login.as_ref().map(ServerLogin::url)
    }

    pub fn with_pool(db: PgPool, data: &Path) -> Result<Self> {
        Self::with_options(db, data, None, None)
    }

    pub fn with_options(
        db: PgPool,
        data: &Path,
        remote_blobs: Option<Arc<dyn RemoteBlobStore>>,
        event_bus_url: Option<&str>,
    ) -> Result<Self> {
        let blobs = open_blobs(data, db.clone(), remote_blobs)?;
        let events = EventBus::from_url(db.clone(), event_bus_url)?;
        let settings = Settings::new(db.clone());
        let iam = Iam::new(db.clone(), Audit::new(db.clone(), settings.clone()));
        let files = Files::new(db.clone(), Arc::clone(&blobs), iam.clone());
        let users = Users::new(db.clone(), files.gate().clone());
        node_events::listen(
            db.clone(),
            node_events::Kept {
                users: users.clone(),
                iam: iam.clone(),
            },
        );
        let identity = Identity::new(db.clone(), settings.clone(), users.clone());
        let notifications = notifications::Notifications::new(db.clone());
        build_cloud(
            CoreBase {
                db,
                blobs,
                events,
                settings,
                iam,
                files,
                users,
                identity,
                notifications,
            },
            data,
        )
    }
}

fn pool(max_connections: u32) -> PgPoolOptions {
    pools::options()
        .max_connections(max_connections)
        .acquire_timeout(ACQUIRE_TIMEOUT)
        .idle_timeout(IDLE)
        .after_connect(|connection, _| {
            Box::pin(async move {
                sqlx::query(SESSION_LIMITS).execute(connection).await?;
                Ok(())
            })
        })
}

struct CoreBase {
    db: PgPool,
    blobs: Arc<Blobs>,
    events: EventBus,
    settings: Settings,
    iam: Iam,
    files: Files,
    users: Users,
    identity: Identity,
    notifications: notifications::Notifications,
}

fn build_cloud(base: CoreBase, data: &Path) -> Result<Cloud> {
    let CoreBase {
        db,
        blobs,
        events,
        settings,
        iam,
        files,
        users,
        identity,
        notifications,
    } = base;
    let audit = identity.audit.clone();
    Ok(Cloud {
        access: access::Access::new(db.clone(), events.clone()),
        agents: Agents::new(db.clone(), files.clone()),
        backups: Backups::new(db.clone(), Arc::clone(&blobs), data.to_path_buf()),
        blobs: Arc::clone(&blobs),
        calendars: calendars_of(&db, &iam, &notifications),
        chat: Chat::new(db.clone(), Arc::clone(&blobs)),
        collections: Collections::new(db.clone(), iam.clone()),
        plugin_changes: capabilities::PluginChanges::new(db.clone()),
        live_rooms: capabilities::LiveRooms::new(db.clone()),
        plugins: plugins::Plugins::new(db.clone()),
        events,
        groups: Groups::new(db.clone()),
        home: home_of(&db, &files, &identity, &users),
        instance: instance::Instance::new(db.clone(), settings.clone(), iam.clone(), audit.clone()),
        iam: iam.clone(),
        profiles: profile::Profiles::new(db.clone(), users.clone()),
        identity,
        jobs: Jobs::new(db.clone()),
        locks: Locks::new(db.clone()),
        mail: Mail::new(db.clone(), files.clone()),
        notifications,
        properties: Properties::new(db.clone()),
        search: search::Search::new(db.clone(), files.clone(), settings.clone(), audit),
        settings,
        shares: Shares::new(db.clone(), files.clone(), iam.clone()),
        teams: Teams::new(db.clone(), files.clone()),
        transfers: transfers::Transfers::default(),
        tokens: Tokens::new(db.clone(), users.clone()),
        uploads: Uploads::open(data.join("uploads"), blobs)?,
        files,
        users,
        owner: db.clone(),
        server_login: None,
        db,
    })
}

fn open_blobs(
    data: &Path,
    db: PgPool,
    remote: Option<Arc<dyn RemoteBlobStore>>,
) -> Result<Arc<Blobs>> {
    std::fs::create_dir_all(data)?;
    let mut store = Blobs::open(data)?.with_registry(db);
    if let Some(remote) = remote {
        store = store.with_remote(remote);
    }
    Ok(Arc::new(store))
}

fn home_of(db: &PgPool, files: &Files, identity: &Identity, users: &Users) -> home::Home {
    home::Home::new(
        db.clone(),
        files.clone(),
        identity.notices.clone(),
        users.clone(),
    )
}

fn calendars_of(db: &PgPool, iam: &Iam, notifications: &notifications::Notifications) -> Calendars {
    Calendars::new(
        Collections::new(db.clone(), iam.clone()),
        notifications.clone(),
    )
}
