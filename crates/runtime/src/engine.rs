use std::{num::NonZeroUsize, sync::Arc};

use wash_runtime::{
    engine::{
        Engine, EngineBuilder, guest_memory::GuestMemoryMode, host_memory::HostMemoryBudgets,
    },
    host::{Host, HostBuilder},
};
use wasmtime::PoolingAllocationConfig;

use crate::{
    broker::BrokerPlugin,
    error::{Error, Result},
    limits::Limits,
    ready::Handed,
};

const HOST_BYTES_PER_VALUE_BYTE: usize = 48;
const CORE_INSTANCE_METADATA_BYTES: usize = 1024 * 1024;

fn pooling(limits: &Limits) -> PoolingAllocationConfig {
    let stores = limits.max_live_stores();
    let mut pool = PoolingAllocationConfig::new();
    pool.total_component_instances(stores)
        .total_core_instances(stores.saturating_mul(limits.max_core_instances_per_component))
        .total_memories(stores.saturating_mul(limits.max_memories_per_component))
        .total_tables(stores.saturating_mul(limits.max_tables_per_component))
        .total_stacks(stores)
        .max_core_instances_per_component(limits.max_core_instances_per_component)
        .max_memories_per_component(limits.max_memories_per_component)
        .max_tables_per_component(limits.max_tables_per_component)
        .max_component_instance_size(CORE_INSTANCE_METADATA_BYTES)
        .max_memory_size(limits.max_store_memory_bytes)
        .table_elements(limits.max_table_elements);
    pool
}

fn configured(limits: &Limits) -> EngineBuilder {
    let stores = limits.max_live_stores();
    let hostcall_fuel = limits
        .max_value_bytes
        .saturating_mul(HOST_BYTES_PER_VALUE_BYTE);
    Engine::builder()
        .with_fuel_consumption(true)
        .with_host_memory(HostMemoryBudgets {
            max_guest_memory: limits.max_total_memory_bytes as u64,
            default_heap_memory: limits.max_store_memory_bytes as u64,
            max_memories: stores.saturating_mul(limits.max_memories_per_component),
            core_instances: stores.saturating_mul(limits.max_core_instances_per_component),
        })
        .with_guest_memory_mode(GuestMemoryMode::Enforce)
        .with_hostcall_fuel(NonZeroUsize::new(hostcall_fuel).unwrap_or(NonZeroUsize::MIN))
}

pub(crate) fn compiler(limits: &Limits) -> anyhow::Result<wasmtime::Engine> {
    let engine = configured(limits)
        .with_pooling_allocator(false)
        .without_max_process_memory()
        .build()?;
    Ok(engine.inner().clone())
}

pub(crate) fn engine(limits: &Limits, ready: Arc<Handed>) -> Result<Engine> {
    configured(limits)
        .with_pooling_allocator(true)
        .with_pooling_config(pooling(limits))
        .with_cache(ready)
        .build()
        .map_err(|error| Error::Unavailable(format!("{error:#}")))
}

pub(crate) async fn host(engine: Engine, plugin: Arc<BrokerPlugin>) -> Result<Arc<Host>> {
    let start = async {
        HostBuilder::new()
            .with_engine(engine)
            .with_plugin(plugin)?
            .build()?
            .start()
            .await
    };
    start
        .await
        .map_err(|error: anyhow::Error| Error::Unavailable(format!("{error:#}")))
}
