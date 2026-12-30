use acloud_apps::DEFAULT_COMPONENT_SCOPE;
use acloud_core::Cloud;

pub async fn shows_position(cloud: &Cloud) -> acloud_base::Result<bool> {
    let served = cloud.served.table(DEFAULT_COMPONENT_SCOPE).await?;
    Ok(served.has_positions)
}
