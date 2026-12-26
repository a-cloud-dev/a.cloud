#![expect(clippy::unwrap_used)]

use acloud_apps::{ArtifactRef, ComponentError, Cutover, Expected, Generation, To, switch};
use acloud_core::Cloud;
use acloud_core::iam::By;

pub async fn turn(cloud: &Cloud, plugin: &str, is_on: bool) -> Result<(), ComponentError> {
    let mut tx = cloud.base.begin();
    acloud_apps::turn(&mut tx, plugin, is_on, &By::System("test")).await?;
    Ok(tx.commit().await?)
}

pub async fn uninstall(cloud: &Cloud, plugin: &str) -> Result<(), ComponentError> {
    let mut tx = cloud.base.begin();
    acloud_apps::uninstall(&mut tx, plugin, &By::System("test")).await?;
    Ok(tx.commit().await?)
}

pub async fn switched(cloud: &Cloud, scope: &str, artifacts: &[ArtifactRef]) -> Generation {
    let mut tx = cloud.base.begin();
    let to = To::Releases(artifacts);
    let by = By::System("test");
    let generation = switch(&mut tx, scope, to, Expected::Current, Cutover::Drain, &by)
        .await
        .unwrap();
    tx.commit().await.unwrap();
    generation
}
