use std::time::Duration;

use wash_runtime::engine::host_memory::detected_memory_limit;

const MIB: usize = 1024 * 1024;
const LEAST_FOR_APPS: usize = 256 * MIB;
const MOST_FOR_APPS: usize = 1024 * MIB;

#[derive(Clone, Debug)]
pub struct Limits {
    pub max_component_bytes: usize,
    pub max_store_memory_bytes: usize,
    pub max_total_memory_bytes: usize,
    pub max_plugin_memory_bytes: usize,
    pub max_memories_per_component: u32,
    pub max_tables_per_component: u32,
    pub max_table_elements: usize,
    pub max_core_instances_per_component: u32,
    pub max_host_resources: usize,
    pub max_value_bytes: usize,
    pub max_value_depth: usize,
    pub max_call_depth: usize,
    pub max_hops: u32,
    pub max_platform_calls: u32,
    pub max_concurrent_calls: usize,
    pub max_places_per_plugin: usize,
    pub max_concurrent_per_plugin: usize,
    pub max_concurrent_per_tenant: usize,
    pub max_permanent_parts: usize,
    pub max_part_memory_bytes: usize,
    pub max_part_connections: usize,
    pub max_part_steps: usize,
    pub max_part_cores: u32,
    pub max_queued_calls: usize,
    pub max_queued_per_tenant: usize,
    pub max_queued_per_plugin: usize,
    pub max_fuel: u64,
    pub max_timeout: Duration,
    pub fuel_yield_interval: u64,
    pub platform_call_fuel: u64,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            max_component_bytes: 8 * MIB,
            max_store_memory_bytes: 64 * MIB,
            max_total_memory_bytes: MOST_FOR_APPS,
            max_plugin_memory_bytes: MOST_FOR_APPS / 4,
            max_memories_per_component: 2,
            max_tables_per_component: 8,
            max_table_elements: 10_000,
            max_core_instances_per_component: 16,
            max_host_resources: 128,
            max_value_bytes: MIB,
            max_value_depth: 32,
            max_call_depth: 8,
            max_hops: 256,
            max_platform_calls: 10_000,
            max_concurrent_calls: 32,
            max_places_per_plugin: 16,
            max_concurrent_per_plugin: 32,
            max_concurrent_per_tenant: 16,
            max_permanent_parts: 32,
            max_part_memory_bytes: MOST_FOR_APPS / 2,
            max_part_connections: 8_000,
            max_part_steps: 16,
            max_part_cores: half_of_the_cores(),
            max_queued_calls: 256,
            max_queued_per_tenant: 64,
            max_queued_per_plugin: 128,
            max_fuel: 1_000_000_000,
            max_timeout: Duration::from_secs(30),
            fuel_yield_interval: 100_000,
            platform_call_fuel: 10_000,
        }
    }
}

impl Limits {
    pub fn for_this_server() -> Self {
        Self::within(detected_memory_limit())
    }

    pub(crate) fn within(memory: Option<u64>) -> Self {
        let half = usize::try_from(memory.unwrap_or(0) / 2).unwrap_or(MOST_FOR_APPS);
        let for_apps = half.clamp(LEAST_FOR_APPS, MOST_FOR_APPS);
        Self {
            max_total_memory_bytes: for_apps,
            max_part_memory_bytes: for_apps / 2,
            max_plugin_memory_bytes: for_apps / 4,
            ..Self::default()
        }
    }

    pub(crate) fn max_live_stores(&self) -> u32 {
        let stores = self
            .max_concurrent_calls
            .saturating_mul(self.max_call_depth)
            .saturating_add(self.max_permanent_parts);
        u32::try_from(stores.max(1)).unwrap_or(u32::MAX)
    }
}

fn half_of_the_cores() -> u32 {
    let cores = std::thread::available_parallelism().map_or(1, std::num::NonZero::get);
    u32::try_from((cores / 2).max(1)).unwrap_or(1)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn limits_of_all_servers() -> [Limits; 5] {
        [None, Some(256), Some(1024), Some(1536), Some(1 << 20)]
            .map(|mib: Option<u64>| Limits::within(mib.map(|mib| mib << 20)))
    }

    #[test]
    fn apps_leave_the_server_half_of_its_memory() {
        let of = |mib: u64| Limits::within(Some(mib << 20)).max_total_memory_bytes / MIB;

        assert_eq!([512, 1024, 1536, 2048].map(of), [256, 512, 768, 1024]);
        assert_eq!(of(1 << 20), 1024);
    }

    #[test]
    fn a_server_of_unknown_or_little_memory_still_runs_apps() {
        for limits in [Limits::within(None), Limits::within(Some(1))] {
            assert_eq!(limits.max_total_memory_bytes, 256 * MIB);
        }
    }

    #[test]
    fn one_app_gets_at_most_half_of_what_all_calls_share() {
        for limits in limits_of_all_servers() {
            let for_calls = limits.max_total_memory_bytes - limits.max_part_memory_bytes;

            assert!(limits.max_places_per_plugin * 2 <= limits.max_concurrent_calls);
            assert!(limits.max_queued_per_plugin * 2 <= limits.max_queued_calls);
            assert!(limits.max_plugin_memory_bytes * 2 <= for_calls);
            assert!(limits.max_store_memory_bytes <= limits.max_plugin_memory_bytes);
        }
    }
}
