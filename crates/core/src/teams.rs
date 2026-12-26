use acloud_base::secret::unix_now;
use acloud_base::{Db, Error, Result, Tx};
use acloud_files::names::validate_name;
use acloud_files::teams::{self, Change, TeamFolder};
use acloud_people::users::{
    add_team_account, remove_team_account, rename_team_account, set_team_quota,
};

#[derive(Clone)]
pub struct Teams {
    base: Db,
}

impl Teams {
    pub(crate) const fn new(base: Db) -> Self {
        Self { base }
    }

    pub async fn list(&self) -> Result<Vec<TeamFolder>> {
        teams::list(&mut *self.base.connection().await?).await
    }

    pub async fn find(&self, id: i64) -> Result<TeamFolder> {
        teams::find(&mut *self.base.connection().await?, id).await
    }

    pub async fn create(&self, name: &str, quota: Option<i64>) -> Result<TeamFolder> {
        require_quota(quota)?;
        let name = validate_name(name)?;
        let mut tx = self.base.begin();
        let account = add_team_account(tx.conn().await?, &name, quota, unix_now()).await?;
        let folder = teams::create(&mut tx, account, &name).await?;
        tx.commit().await?;
        Ok(folder)
    }

    pub async fn change(&self, id: i64, change: Change<'_>) -> Result<TeamFolder> {
        let mut tx = self.base.begin();
        let folder = Self::changed(&mut tx, id, change).await?;
        tx.commit().await?;
        Ok(folder)
    }

    pub async fn update(
        &self,
        id: i64,
        name: Option<&str>,
        quota: Option<i64>,
    ) -> Result<TeamFolder> {
        require_quota(quota)?;
        let mut tx = self.base.begin();
        let folder = match name {
            Some(name) => Self::changed(&mut tx, id, Change::Name(name)).await?,
            None => teams::find(tx.conn().await?, id).await?,
        };
        if folder.deleted_at.is_some() {
            return Err(Error::NotFound);
        }
        let c = tx.conn().await?;
        set_team_quota(c, folder.account_id, quota).await?;
        let folder = teams::find(c, id).await?;
        tx.commit().await?;
        Ok(folder)
    }

    pub async fn purge(&self, id: i64) -> Result<()> {
        let mut tx = self.base.begin();
        let folder = teams::purge(&mut tx, id).await?;
        remove_team_account(tx.conn().await?, folder.account_id).await?;
        tx.commit().await
    }

    async fn changed(tx: &mut Tx, id: i64, change: Change<'_>) -> Result<TeamFolder> {
        let folder = teams::change(tx, id, change).await?;
        if matches!(change, Change::Name(_)) {
            rename_team_account(tx.conn().await?, folder.account_id, &folder.name).await?;
        }
        Ok(folder)
    }
}

fn require_quota(quota: Option<i64>) -> Result<()> {
    if quota.is_some_and(|bytes| bytes < 0) {
        return Err(Error::invalid("quota", "use zero or more bytes"));
    }
    Ok(())
}
