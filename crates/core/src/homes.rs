use acloud_base::notices::forget_person;
use acloud_base::{Ctx, Db, Error, Result, Tx};
use acloud_files::{Which, find, handover, homes};
use acloud_people::identity::forget_notices;
use acloud_people::{Destination, Way};
use async_trait::async_trait;

use crate::iam::Iam;

#[derive(Clone)]
pub struct Homes {
    base: Db,
    iam: Iam,
}

impl Homes {
    pub(crate) const fn new(base: Db, iam: Iam) -> Self {
        Self { base, iam }
    }
}

async fn is_forgotten(tx: &mut Tx, account: i64, most: i64) -> Result<bool> {
    let c = tx.conn().await?;
    Ok(forget_person(c, account, most).await? && forget_notices(c, account, most).await?)
}

const fn receiver(to: Destination) -> handover::Receiver {
    handover::Receiver {
        account: to.owner,
        folder: to.folder,
    }
}

const fn on_files(way: Way) -> handover::Way {
    handover::Way {
        from: way.from,
        to: way.to,
        folder: way.folder,
    }
}

#[async_trait]
impl acloud_people::Homes for Homes {
    async fn open(&self, tx: &mut Tx, account: i64) -> Result<()> {
        homes::open(tx, account).await.map(|_| ())
    }

    async fn require_room(&self, tx: &mut Tx, from: i64, to: Destination) -> Result<()> {
        handover::require_room(tx, from, receiver(to)).await
    }

    async fn wrap(&self, tx: &mut Tx, from: i64, name: &str) -> Result<i64> {
        handover::wrap(tx, from, name).await
    }

    async fn hand(&self, tx: &mut Tx, way: Way, most: i64) -> Result<bool> {
        Ok(handover::step(tx, on_files(way), most).await?
            && is_forgotten(tx, way.from, most).await?)
    }

    async fn take_back(&self, tx: &mut Tx, account: i64, from: i64, most: i64) -> Result<bool> {
        handover::take_back(tx, account, from, most).await
    }

    async fn arrive(&self, tx: &mut Tx, way: Way, to: Destination, name: &str) -> Result<()> {
        handover::arrive(tx, on_files(way), receiver(to), name).await
    }

    async fn close(&self, tx: &mut Tx, account: i64) -> Result<()> {
        homes::close(tx, account).await
    }

    async fn clear(&self, tx: &mut Tx, account: i64, most: i64) -> Result<bool> {
        Ok(homes::clear(tx, account, most).await? && is_forgotten(tx, account, most).await?)
    }

    async fn require_folders(&self, user: i64, folders: &[i64]) -> Result<()> {
        let mut c = self.base.connection().await?;
        let ctx = Ctx::person(user, &self.iam);
        let found = find(&mut c, &ctx, Which::Ids(folders)).await?;
        if folders
            .iter()
            .any(|id| found.iter().all(|one| one.node.id != *id))
        {
            return Err(Error::NotFound);
        }
        let is_open = |one: &acloud_files::Entry| one.node.is_dir && one.node.trashed_at.is_none();
        if found.iter().all(is_open) {
            Ok(())
        } else {
            Err(Error::invalid("folders", "only folders can be chosen"))
        }
    }
}
