use std::sync::Arc;

use acloud_base::rights::Proof;
use acloud_store::SecretVault;
use sqlx::pool::PoolConnection;
use sqlx::{PgPool, Postgres};

use crate::live::LiveDocuments;
use crate::secrets::Vault;
use crate::{
    AppBlobs, Directory, Drive, FileAccess, FileGifts, Notices, OutgoingMail, OwnKeys,
    PreviewPainter, SearchIndex, Secrets, Servers, Settings, Uploads, Webhooks, WorkQueue,
};
use acloud_core::Cloud;
use acloud_rights::Result as CapabilityResult;
use acloud_rights::resources::Resources;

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
    pub notices: Notices,
    pub settings: Settings,
    pub servers: Servers,
    pub secrets: Secrets,
    pub keys: OwnKeys,
    pub webhooks: Webhooks,
    db: PgPool,
    proof: Proof,
}

impl Host {
    pub fn new(cloud: &Cloud, outside: Outside) -> Self {
        let db = cloud.db.clone();
        let vault = Vault::new(outside.vault);
        let blobs = AppBlobs::new(db.clone(), cloud.blobs.clone());
        let uploads = Uploads::new(blobs.clone());
        let files = FileAccess::new(db.clone(), cloud.iam.clone());
        Self {
            resources: Resources::new(db.clone()),
            directory: Directory::new(db.clone()),
            work: WorkQueue::new(db.clone()),
            outgoing: OutgoingMail::new(db.clone(), blobs.clone()),
            blobs,
            live: LiveDocuments::new(db.clone()),
            drive: Drive::new(files.clone(), uploads.clone(), outside.painter),
            uploads,
            gifts: FileGifts::new(db.clone(), cloud.iam.clone()),
            search: SearchIndex::new(db.clone()),
            notices: Notices::new(files.clone(), db.clone()),
            files,
            settings: Settings::new(db.clone()),
            servers: Servers::new(db.clone()),
            secrets: Secrets::new(db.clone(), vault.clone()),
            keys: OwnKeys::new(db.clone(), vault.clone()),
            webhooks: Webhooks {
                db: db.clone(),
                vault,
                public_url: outside.public_url.trim_end_matches('/').into(),
            },
            db,
            proof: cloud.proof.clone(),
        }
    }

    pub async fn connection(&self) -> CapabilityResult<PoolConnection<Postgres>> {
        Ok(self.db.acquire().await?)
    }

    pub const fn proof(&self) -> &Proof {
        &self.proof
    }

    pub async fn prepare_work(&self, scope: &str, now: i64) -> CapabilityResult<()> {
        self.work.fan_out(scope).await?;
        self.search.take_in(scope).await?;
        self.gifts.watch(scope, now).await;
        let seconds = now.div_euclid(MICROS);
        self.blobs.drop_abandoned(seconds).await?;
        self.gifts.drop_unused(seconds).await?;
        self.work.run_schedules(scope, now).await
    }
}
