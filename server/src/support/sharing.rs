use acloud_base::{Result, only};
use acloud_core::Cloud;
use acloud_files::shares::{Changes, Grantee, Of, Share, Terms, change, list, share, unshare};

use super::drive::person;

pub async fn listed(cloud: &Cloud, user_id: i64, of: Of<'_>) -> Result<Vec<Share>> {
    let mut c = cloud.base.connection().await?;
    list(&mut c, &person(cloud, user_id), of).await
}

pub async fn found(cloud: &Cloud, user_id: i64, id: i64) -> Result<Share> {
    only(listed(cloud, user_id, Of::Ids(&[id])).await?)
}

pub async fn given(
    cloud: &Cloud,
    user_id: i64,
    node: i64,
    with: Grantee,
    terms: &Terms<'_>,
) -> Result<Share> {
    let mut tx = cloud.base.begin();
    let ctx = person(cloud, user_id);
    let made = only(share(&mut tx, &ctx, &[node], &[with], terms).await?)?;
    tx.commit().await?;
    Ok(made)
}

pub async fn changed(cloud: &Cloud, user_id: i64, id: i64, changes: &Changes<'_>) -> Result<Share> {
    let mut tx = cloud.base.begin();
    let ctx = person(cloud, user_id);
    let share = only(change(&mut tx, &ctx, &[id], changes).await?)?;
    tx.commit().await?;
    Ok(share)
}

pub async fn ended(cloud: &Cloud, user_id: i64, id: i64) -> Result<()> {
    let mut tx = cloud.base.begin();
    unshare(&mut tx, &person(cloud, user_id), &[id]).await?;
    tx.commit().await
}
