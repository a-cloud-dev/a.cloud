pub use acloud_base::address_key;
pub use acloud_people::agents;
pub mod backup;
pub mod capabilities;
pub mod confirmations;
mod connection_room;
pub mod events;
pub mod health;
mod history;
pub mod home;
mod homes;
pub mod iam;
pub use acloud_people::identity;
pub mod installations;
pub mod instance;
pub mod jobs;
mod kept_encodings;
pub mod news;
pub mod notifications;
pub mod page_files;
pub use acloud_people::profile;
pub mod seals;
pub mod security_overview;
mod server_login;
pub mod servers;
pub mod sources;
pub mod storage_summary;
pub mod teams;
#[cfg(feature = "testing")]
pub mod testing;
pub use acloud_people::tokens;
pub mod transfers;
pub use acloud_people::users;

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use acloud_apps::Served;
use acloud_base::rights::Proof;
use acloud_base::{Db, Error, Result, error, secret};
use acloud_files::blobs::{Blobs, Remote};
use acloud_files::uploads::Uploads;
use acloud_rights::Rights;
use acloud_rights::zones::Access;
use acloud_search::Search;
use sqlx::pool::PoolConnection;
use sqlx::postgres::PgPoolOptions;
use sqlx::{Connection, PgConnection, PgPool, Postgres};

pub use connection_room::{most_connections, request_connections};
pub use kept_encodings::KeptEncodings;
pub use server_login::ServerLogin;

pub use events::{CHANNEL_PLUGINS_CHANGED, CHANNEL_SUITE_EVENTS, EventBus, EventEnvelope};

use agents::Agents;
use backup::Backups;
use homes::Homes;
use iam::{AppRights, Iam, Targets};
use identity::Identity;
use jobs::Jobs;
use teams::Teams;
use tokens::Tokens;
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
    pub access: Access,
    pub agents: Agents,
    pub backups: Backups,
    pub blobs: Blobs,
    pub confirmations: confirmations::Confirmations,
    pub events: EventBus,
    pub home: home::Home,
    pub iam: Iam,
    pub app_rights: AppRights,
    pub identity: Identity,
    pub installations: installations::Installations,
    pub instance: instance::Instance,
    pub profiles: profile::Profiles,
    pub jobs: Jobs,
    pub news: news::News,
    pub notifications: notifications::Notifications,
    pub notices: EventBus,
    pub page_files: page_files::PageFiles,
    pub served: Served,
    pub known_rights: Rights,
    pub proof: Proof,
    pub readers: sources::Readers,
    pub search: Search,
    pub servers: servers::Servers,
    pub teams: Teams,
    pub tokens: Tokens,
    pub transfers: transfers::Transfers,
    pub uploads: Uploads,
    pub users: Users,
    pub base: Db,
    pub db: PgPool,
    pub owner: PgPool,
    server_login: Option<ServerLogin>,
}

async fn migrated(url: &str) -> Result<PgConnection> {
    let mut database = PgConnection::connect(url).await?;
    let mut migrator = sqlx::migrate!();
    history::refuse_earlier(&mut database, &migrator).await?;
    history::refuse_unbearable(&mut database, &migrator).await?;
    migrator.set_ignore_missing(true);
    migrator.run(&mut database).await?;
    if let Err(error) = acloud_search::update_vectors(&mut database).await {
        tracing::warn!(%error, "the vector extension of the database keeps its old version");
    }
    Ok(database)
}

#[derive(Clone)]
pub struct CloudConfig {
    pub database_url: String,
    pub data: PathBuf,
    pub max_connections: u32,
    pub app_key: String,
}

impl Cloud {
    pub async fn all_groups(&self) -> Result<Vec<acloud_people::groups::Group>> {
        let mut connection = self.base.connection().await?;
        acloud_people::groups::groups(&mut connection, acloud_people::groups::Which::All).await
    }

    #[must_use]
    pub fn rights(&self) -> Rights {
        self.known_rights.followed(self.proof.clone())
    }

    pub async fn connection(&self) -> Result<PoolConnection<Postgres>> {
        Ok(self.db.acquire().await?)
    }

    pub async fn open(config: &CloudConfig) -> Result<Self> {
        Self::open_with(config, None, None).await
    }

    pub async fn open_with(
        config: &CloudConfig,
        remote_blobs: Option<Remote>,
        event_bus_url: Option<&str>,
    ) -> Result<Self> {
        let login = ServerLogin::derive(&config.database_url, &config.app_key)?;
        let mut migrating = migrated(&config.database_url).await?;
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
        Ok(cloud)
    }

    pub async fn has_outstanding_migrations(database_url: &str) -> Result<bool> {
        let mut database = PgConnection::connect(database_url).await?;
        let is_set_up: bool =
            sqlx::query_scalar("SELECT to_regclass('_sqlx_migrations') IS NOT NULL")
                .fetch_one(&mut database)
                .await?;
        if !is_set_up {
            return Ok(false);
        }
        let applied: Vec<i64> =
            sqlx::query_scalar("SELECT version FROM _sqlx_migrations WHERE success")
                .fetch_all(&mut database)
                .await?;
        database.close().await?;
        Ok(sqlx::migrate!()
            .iter()
            .any(|migration| !applied.contains(&migration.version)))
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
        remote_blobs: Option<Remote>,
        event_bus_url: Option<&str>,
    ) -> Result<Self> {
        let base = Db::new(db.clone());
        std::fs::create_dir_all(data)?;
        let blobs = Blobs::open(base.clone(), data, remote_blobs)?;
        let notices = EventBus::postgres(db.clone());
        let events = EventBus::from_url(&notices, event_bus_url)?;
        let proof = Proof::default();
        let iam = Iam::new(base.clone(), proof.clone(), Arc::new(Targets));
        let homes = Homes::new(base.clone(), iam.clone());
        let users = Users::new(db.clone(), base.clone(), Arc::new(homes.clone()));
        let identity = Identity::new(db.clone(), users.clone());
        let notifications = notifications::Notifications::new(db.clone());
        build_cloud(
            CoreBase {
                base,
                db,
                blobs,
                notices,
                events,
                iam,
                homes,
                users,
                identity,
                notifications,
                proof,
            },
            data,
        )
    }
}

fn pool(max_connections: u32) -> PgPoolOptions {
    acloud_base::pool::options()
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
    base: Db,
    db: PgPool,
    blobs: Blobs,
    notices: EventBus,
    events: EventBus,
    iam: Iam,
    homes: Homes,
    users: Users,
    identity: Identity,
    notifications: notifications::Notifications,
    proof: Proof,
}

fn build_cloud(base: CoreBase, data: &Path) -> Result<Cloud> {
    let CoreBase {
        base,
        db,
        blobs,
        notices,
        events,
        iam,
        homes,
        users,
        identity,
        notifications,
        proof,
    } = base;
    let readers = sources::Readers::default();
    let servers = servers::Servers::new(db.clone());
    Ok(Cloud {
        access: Access::new(base.clone(), proof.clone()),
        agents: Agents::new(db.clone(), Arc::new(homes)),
        backups: Backups::new(db.clone(), blobs.clone(), data.to_path_buf()),
        blobs: blobs.clone(),
        confirmations: confirmations::Confirmations::new(db.clone()),
        news: news::News::new(notices.clone()),
        notices,
        page_files: page_files::PageFiles::new(db.clone()),
        served: Served::new(db.clone(), proof.clone()),
        known_rights: Rights::new(db.clone()),
        proof: proof.clone(),
        events,
        home: home::Home::new(
            db.clone(),
            base.clone(),
            iam.clone(),
            identity.notices.clone(),
        ),
        installations: installations::Installations::new(db.clone()),
        instance: instance::Instance::new(db.clone(), iam.clone(), proof),
        iam: iam.clone(),
        app_rights: AppRights::new(db.clone(), iam.clone()),
        profiles: profile::Profiles::new(db.clone()),
        identity,
        jobs: Jobs::new(db.clone()),
        notifications,
        search: sources::search(&base, blobs.clone(), readers.clone()),
        readers,
        servers: servers.clone(),
        teams: Teams::new(base.clone(), users.clone()),
        transfers: transfers::Transfers::default().among(servers),
        tokens: Tokens::new(db.clone(), users.clone()),
        uploads: Uploads::new(Db::new(db.clone()), blobs),
        users,
        base,
        owner: db.clone(),
        server_login: None,
        db,
    })
}
