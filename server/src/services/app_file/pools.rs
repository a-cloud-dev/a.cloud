use acloud_api::PlannedPool;
use acloud_core::Cloud;
use acloud_core::servers::GENERAL;

use super::Problem;
use crate::services::connections;

fn is_growing(pool: &PlannedPool) -> bool {
    pool.to.unwrap_or_default() > pool.from.unwrap_or_default()
}

pub(super) async fn lacks_room(
    cloud: &Cloud,
    (pools, servers): (&[PlannedPool], u32),
) -> Result<Vec<String>, Problem> {
    if !pools.iter().any(is_growing) {
        return Ok(Vec::new());
    }
    let general = cloud.servers.duty().seen.running(GENERAL).max(1);
    let all = general.saturating_add(servers as usize);
    let each = connections(cloud);
    let (needed, accepted) = (
        all.saturating_mul(each),
        cloud.accepted_connections().await?,
    );
    if needed <= accepted {
        return Ok(Vec::new());
    }
    Ok(vec![format!(
        "The pools want {servers} servers. With the general ones that makes {all}, and each opens \
         up to {each} connections to the database: {needed} in all, but it accepts only \
         {accepted}. Want fewer servers, or raise PG_MAX_CONNECTIONS first."
    )])
}

pub(super) fn with_running(cloud: &Cloud, pools: Vec<PlannedPool>) -> Vec<PlannedPool> {
    let duty = cloud.servers.duty();
    let pools = pools.into_iter().map(|pool| PlannedPool {
        running: u32::try_from(duty.seen.running(&pool.pool)).unwrap_or(u32::MAX),
        ..pool
    });
    pools.collect()
}
