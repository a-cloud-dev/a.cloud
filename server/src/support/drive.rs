use std::collections::HashMap;

use acloud_base::{Ask, Ctx, Error, Place, Result, only};
use acloud_core::Cloud;
use acloud_files::blobs::StoredBlob;
use acloud_files::{
    Condition, Entry, Of, Put, Relocation, Target, To, Usage, View, Which, Written, find, list,
    put, relocate, usage,
};

const PAGE: u16 = 2000;

pub fn person(cloud: &Cloud, user_id: i64) -> Ctx<'_> {
    Ctx::person(user_id, &cloud.iam)
}

pub async fn entries(cloud: &Cloud, user_id: i64, which: Which<'_>) -> Result<Vec<Entry>> {
    let mut c = cloud.base.connection().await?;
    find(&mut c, &person(cloud, user_id), which).await
}

pub async fn entry(cloud: &Cloud, user_id: i64, id: i64) -> Result<Entry> {
    only(entries(cloud, user_id, Which::Ids(&[id])).await?)
}

pub async fn at_path(cloud: &Cloud, user_id: i64, path: &[String]) -> Result<Entry> {
    only(entries(cloud, user_id, Which::Path(path)).await?)
}

pub async fn first(cloud: &Cloud, user_id: i64, of: Of<'_>, most: u16) -> Result<Vec<Entry>> {
    let mut c = cloud.base.connection().await?;
    let ctx = person(cloud, user_id);
    let page = list(&mut c, &ctx, of, &View::default(), &Ask::first(most)).await?;
    Ok(page.items)
}

pub async fn all(cloud: &Cloud, user_id: i64, of: Of<'_>) -> Result<Vec<Entry>> {
    let mut c = cloud.base.connection().await?;
    let ctx = person(cloud, user_id);
    let mut ask = Ask::first(PAGE);
    let mut found = Vec::new();
    loop {
        let page = list(&mut c, &ctx, of, &View::default(), &ask).await?;
        found.extend(page.items);
        let Some(next) = page.next else {
            return Ok(found);
        };
        ask.from = Place::After(next);
    }
}

pub async fn used_by(cloud: &Cloud, people: &[i64]) -> Result<HashMap<i64, Usage>> {
    let mut c = cloud.base.connection().await?;
    usage(&mut c, people).await
}

pub async fn usage_of(cloud: &Cloud, user_id: i64) -> Result<Usage> {
    let mut used = used_by(cloud, &[user_id]).await?;
    used.remove(&user_id).ok_or(Error::NotFound)
}

pub async fn put_at(
    cloud: &Cloud,
    user_id: i64,
    to: To<'_>,
    blob: &StoredBlob,
    mtime: Option<i64>,
) -> Result<Written> {
    let new = Put {
        to,
        blob,
        mtime,
        checksum: None,
        condition: Condition::None,
        draft: None,
    };
    let mut tx = cloud.base.begin();
    let written = put(&mut tx, &person(cloud, user_id), &new).await?;
    tx.commit().await?;
    Ok(written)
}

pub async fn move_to(
    cloud: &Cloud,
    user_id: i64,
    id: i64,
    (folder, name): (i64, &str),
) -> Result<()> {
    let target = Target {
        folder,
        name: Some(name),
        is_overwrite: false,
    };
    let mut tx = cloud.base.begin();
    let ctx = person(cloud, user_id);
    relocate(&mut tx, &ctx, &[id], &target, Relocation::Move).await?;
    tx.commit().await
}
