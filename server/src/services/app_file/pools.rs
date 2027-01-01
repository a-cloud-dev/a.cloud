use std::collections::BTreeMap;

use acloud_api::PlannedPool;
use acloud_core::Cloud;

use super::Problem;
use crate::services::connections;

fn is_growing(pool: &PlannedPool) -> bool {
    pool.to.unwrap_or_default() > pool.from.unwrap_or_default()
}

fn missing(reported: &[(String, usize)], wanted: &BTreeMap<String, u32>) -> usize {
    let lacking = wanted.iter().map(|(name, servers)| {
        let running = reported.iter().filter(|(pool, _)| pool == name).count();
        (*servers as usize).saturating_sub(running)
    });
    lacking.sum()
}

pub(super) async fn lacks_room(
    cloud: &Cloud,
    (pools, wanted): (&[PlannedPool], &BTreeMap<String, u32>),
) -> Result<Vec<String>, Problem> {
    if !pools.iter().any(is_growing) {
        return Ok(Vec::new());
    }
    let each = connections(cloud);
    let reported = cloud.connections_of_pools().await?;
    let open = match reported.as_slice() {
        [] => each,
        running => running.iter().map(|(_, open)| open).sum(),
    };
    let missing = missing(&reported, wanted);
    let needed = open.saturating_add(missing.saturating_mul(each));
    let accepted = cloud.accepted_connections().await?;
    if needed <= accepted {
        return Ok(Vec::new());
    }
    Ok(vec![format!(
        "The servers that run open up to {open} connections to the database, and the {missing} \
         that are still missing for the pools open up to {each} each: {needed} in all, but it \
         accepts only {accepted}. Want fewer servers, or raise PG_MAX_CONNECTIONS first."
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
