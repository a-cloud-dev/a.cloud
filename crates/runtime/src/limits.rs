use std::time::Duration;

const MIB: usize = 1024 * 1024;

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
            max_total_memory_bytes: 1024 * MIB,
            max_plugin_memory_bytes: 256 * MIB,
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
            max_part_memory_bytes: 512 * MIB,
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

    #[test]
    fn one_app_gets_at_most_half_of_what_all_calls_share() {
        let limits = Limits::default();
        let for_calls = limits.max_total_memory_bytes - limits.max_part_memory_bytes;

        assert!(limits.max_places_per_plugin * 2 <= limits.max_concurrent_calls);
        assert!(limits.max_queued_per_plugin * 2 <= limits.max_queued_calls);
        assert!(limits.max_plugin_memory_bytes * 2 <= for_calls);
    }
}
