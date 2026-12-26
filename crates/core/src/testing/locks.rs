use acloud_base::{Ctx, Result};
use acloud_files::locks::{self, Lock, NewLock};

use crate::Cloud;

pub async fn lock(cloud: &Cloud, person: i64, new: &NewLock<'_>) -> Result<Lock> {
    let mut tx = cloud.base.begin();
    let taken = locks::lock(&mut tx, &Ctx::person(person, &cloud.iam), new).await?;
    tx.commit().await?;
    Ok(taken)
}

pub async fn unlock(cloud: &Cloud, person: i64, node: i64) -> Result<bool> {
    let mut tx = cloud.base.begin();
    let released = locks::unlock(&mut tx, &Ctx::person(person, &cloud.iam), node, None).await?;
    tx.commit().await?;
    Ok(released)
}

pub async fn sweep(cloud: &Cloud) -> Result<u64> {
    let mut tx = cloud.base.begin();
    let swept = locks::sweep(&mut tx).await?;
    tx.commit().await?;
    Ok(swept)
}
