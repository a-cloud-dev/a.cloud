use acloud_base::{Ctx, Result};
use acloud_files::history;
use acloud_files::previews::{Previews, keep};
use acloud_files::versions::{self, Of, Version};

use crate::Cloud;

pub async fn versions(cloud: &Cloud, person: i64, node: i64) -> Result<Vec<Version>> {
    let mut c = cloud.base.connection().await?;
    versions::list(&mut c, &Ctx::person(person, &cloud.iam), Of::Node(node)).await
}

pub async fn comment(cloud: &Cloud, person: i64, node: i64, body: &str) -> Result<()> {
    let mut tx = cloud.base.begin();
    history::comment(&mut tx, &Ctx::person(person, &cloud.iam), node, body).await?;
    tx.commit().await
}

pub async fn keep_preview(cloud: &Cloud, node: i64, etag: &str, previews: &Previews) -> Result<()> {
    let mut tx = cloud.base.begin();
    keep(&mut tx, node, etag, previews).await?;
    tx.commit().await
}
