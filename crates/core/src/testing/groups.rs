use acloud_people::By;
use acloud_people::groups::{self, Group, GroupChange, Which};

use crate::{Cloud, Result};

const BY: By<'static> = By::System("test");

async fn saved(cloud: &Cloud, change: GroupChange<'_>) -> Result<Group> {
    let mut tx = cloud.base.begin();
    let saved = groups::save_groups(&mut tx, &BY, &[change]).await?;
    tx.commit().await?;
    saved.into_iter().next().ok_or(acloud_base::Error::NotFound)
}

pub async fn create(cloud: &Cloud, name: &str) -> Result<Group> {
    let new = GroupChange {
        name: Some(name),
        ..GroupChange::default()
    };
    saved(cloud, new).await
}

pub async fn set_members(cloud: &Cloud, id: i64, members: &[i64]) -> Result<()> {
    let change = GroupChange {
        id: Some(id),
        name: None,
        members: Some(members),
    };
    saved(cloud, change).await.map(drop)
}

pub async fn set_memberships(cloud: &Cloud, person: i64, group_ids: &[i64]) -> Result<()> {
    let mut tx = cloud.base.begin();
    groups::set_memberships(&mut tx, &BY, person, group_ids).await?;
    tx.commit().await
}

pub async fn delete(cloud: &Cloud, id: i64) -> Result<()> {
    let mut tx = cloud.base.begin();
    groups::delete_groups(&mut tx, &BY, &[id]).await?;
    tx.commit().await
}

pub async fn list(cloud: &Cloud) -> Result<Vec<Group>> {
    groups::groups(&mut *cloud.base.connection().await?, Which::All).await
}

pub async fn of_user(cloud: &Cloud, person: i64) -> Result<Vec<Group>> {
    groups::groups(&mut *cloud.base.connection().await?, Which::Of(person)).await
}

pub async fn members(cloud: &Cloud, id: i64) -> Result<Vec<acloud_people::users::User>> {
    groups::members(&mut *cloud.base.connection().await?, id).await
}
