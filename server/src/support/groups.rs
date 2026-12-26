use acloud_base::Result;
use acloud_core::Cloud;
use acloud_people::groups::{Group, Which, groups};

pub async fn groups_of(cloud: &Cloud, which: Which<'_>) -> Result<Vec<Group>> {
    groups(&mut *cloud.base.connection().await?, which).await
}
