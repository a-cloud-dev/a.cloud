use std::collections::HashMap;

use acloud_base::secret::unix_now;
use acloud_base::{Db, Error, Result, Tx};
use acloud_files::names::validate_name;
use acloud_files::teams::{self, Change, TeamFolder};
use acloud_people::By;
use acloud_people::leaving::{self, Progress};
use acloud_people::users::{Users, add_team_account, rename_team_account, set_team_quota};

#[derive(Clone)]
pub struct Teams {
    base: Db,
    users: Users,
}

impl Teams {
    pub(crate) const fn new(base: Db, users: Users) -> Self {
        Self { base, users }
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

    pub async fn leaving(&self, folders: &[TeamFolder]) -> Result<HashMap<i64, Progress>> {
        let accounts: Vec<i64> = folders.iter().map(|folder| folder.account_id).collect();
        leaving::progress_of(&mut *self.base.connection().await?, &accounts).await
    }

    pub async fn purge(&self, by: &By<'_>, id: i64) -> Result<()> {
        let account = self.begin_purge(by, id).await?;
        self.users.steps().go_on_with(account).await;
        Ok(())
    }

    pub async fn begin_purge(&self, by: &By<'_>, id: i64) -> Result<i64> {
        let mut tx = self.base.begin();
        let folder = teams::held_deleted(&mut tx, id).await?;
        let administrator = by.administering(tx.conn().await?).await?;
        let event = administrator.event("admin.team_folder.purge").about(
            "team_folder",
            &id.to_string(),
            &folder.name,
        );
        leaving::begin(&mut tx, self.users.homes(), folder.account_id, event).await?;
        tx.commit().await?;
        Ok(folder.account_id)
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
