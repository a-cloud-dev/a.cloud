use acloud_base::Result;
use acloud_files::Permissions;
use acloud_files::teams::{Change, TeamFolder};

use crate::teams::Teams;

impl Teams {
    pub async fn set_group(
        &self,
        id: i64,
        group: i64,
        permissions: Permissions,
    ) -> Result<TeamFolder> {
        self.change(id, Change::Group(group, Some(permissions)))
            .await
    }

    pub async fn remove_group(&self, id: i64, group: i64) -> Result<TeamFolder> {
        self.change(id, Change::Group(group, None)).await
    }

    pub async fn rename(&self, id: i64, name: &str) -> Result<TeamFolder> {
        self.change(id, Change::Name(name)).await
    }

    pub async fn set_quota(&self, id: i64, quota: Option<i64>) -> Result<TeamFolder> {
        self.update(id, None, quota).await
    }

    pub async fn delete(&self, id: i64) -> Result<TeamFolder> {
        self.change(id, Change::Deleted(true)).await
    }

    pub async fn restore(&self, id: i64) -> Result<TeamFolder> {
        self.change(id, Change::Deleted(false)).await
    }
}
