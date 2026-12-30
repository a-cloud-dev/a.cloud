use std::sync::Arc;

use acloud_base::rights::Proof;
use acloud_base::{Db, Tx};
use acloud_store::SecretVault;
use sqlx::pool::PoolConnection;
use sqlx::{PgPool, Postgres};

use crate::live::LiveDocuments;
use crate::secrets::Vault;
use crate::{
    AppBlobs, Directory, Drive, FileAccess, FileGifts, Finding, Notices, OutgoingMail, OwnKeys,
    PreviewPainter, SearchIndex, Secrets, Servers, Settings, Uploads, Webhooks, WorkQueue,
};
use acloud_core::Cloud;
use acloud_core::iam::Iam;
use acloud_rights::resources::Resources;
use acloud_rights::{Result as CapabilityResult, Rights};

const MICROS: i64 = 1_000_000;

pub struct Outside {
    pub vault: Arc<dyn SecretVault>,
    pub painter: Arc<dyn PreviewPainter>,
    pub public_url: String,
}

#[derive(Clone)]
pub struct Host {
    pub resources: Resources,
    pub directory: Directory,
    pub work: WorkQueue,
    pub blobs: AppBlobs,
    pub uploads: Uploads,
    pub outgoing: OutgoingMail,
    pub live: LiveDocuments,
    pub files: FileAccess,
    pub drive: Drive,
    pub gifts: FileGifts,
    pub search: SearchIndex,
    pub finding: Finding,
    pub notices: Notices,
    pub settings: Settings,
    pub servers: Servers,
    pub secrets: Secrets,
    pub keys: OwnKeys,
    pub webhooks: Webhooks,
    pub(crate) iam: Iam,
    db: PgPool,
    proof: Proof,
    rights: Rights,
}

impl Host {
    pub fn new(cloud: &Cloud, outside: Outside) -> Self {
        let (db, rights) = (cloud.db.clone(), cloud.known_rights.clone());
        let vault = Vault::new(outside.vault);
        let blobs = AppBlobs::new(db.clone(), cloud.blobs.clone());
        let uploads = Uploads::new(blobs.clone());
        let files = FileAccess::new(db.clone(), cloud.iam.clone());
        Self {
            resources: Resources::new(rights.clone()),
            directory: Directory::new(rights.clone()),
            work: WorkQueue::new(db.clone()),
            outgoing: OutgoingMail::new(rights.clone(), blobs.clone()),
            blobs,
            live: LiveDocuments::new(rights.clone()),
            drive: Drive::new(files.clone(), uploads.clone(), outside.painter),
            uploads,
            gifts: FileGifts::new(db.clone(), cloud.iam.clone()),
            search: SearchIndex::new(db.clone()),
            finding: Finding::new(rights.clone(), vault.clone()),
            notices: Notices::new(files.clone(), rights.clone(), cloud.servers.counter()),
            files,
            settings: Settings::new(db.clone()),
            servers: Servers::new(db.clone()),
            secrets: Secrets::new(db.clone(), vault.clone()),
            keys: OwnKeys::new(db.clone(), vault.clone(), cloud.servers.counter()),
            webhooks: Webhooks {
                db: db.clone(),
                vault,
                public_url: outside.public_url.trim_end_matches('/').into(),
            },
            iam: cloud.iam.clone(),
            db,
            proof: cloud.proof.clone(),
            rights,
        }
    }

    pub async fn connection(&self) -> CapabilityResult<PoolConnection<Postgres>> {
        Ok(self.db.acquire().await?)
    }

    pub(crate) fn begin(&self) -> Tx {
        Db::new(self.db.clone()).begin()
    }

    pub const fn proof(&self) -> &Proof {
        &self.proof
    }

    pub const fn rights(&self) -> &Rights {
        &self.rights
    }

    pub async fn prepare_work(&self, scope: &str, now: i64) -> CapabilityResult<()> {
        self.work.fan_out(scope).await?;
        self.search.take_in(scope).await?;
        self.gifts.watch(scope, now).await;
        let seconds = now.div_euclid(MICROS);
        self.blobs.drop_abandoned(seconds).await?;
        self.gifts.drop_unused(seconds).await?;
        self.drive.forget_rewrites().await?;
        self.work.run_schedules(scope, now).await
    }
}
