use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock};

use serde_json::Value;
use wasmtime::{
    Cache, CacheConfig, Config, Engine, InstanceAllocationStrategy, InstancePre, Linker, Module,
    PoolingAllocationConfig, Store, StoreLimits, StoreLimitsBuilder, Trap,
};

use crate::error::{PluginError, Result};
use crate::host_api::{HostBridge, run_trampoline};

pub const DEFAULT_FUEL: u64 = 5_000_000;
const MAX_MEMORY_BYTES: usize = 64 * 1024 * 1024;
const MAX_OUTPUT_BYTES: usize = 2 * 1024 * 1024;

pub struct WasmCall<'a> {
    pub plugin_id: &'a str,
    pub sha256: &'a str,
    pub wasm_bytes: &'a [u8],
    pub action: &'a str,
    pub payload: &'a Value,
    pub fuel: u64,
    pub bridge: Option<HostBridge>,
}

struct HostState {
    plugin_id: String,
    limits: StoreLimits,
    bridge: Option<HostBridge>,
}

type PreCache = Arc<RwLock<HashMap<(String, String), Arc<InstancePre<HostState>>>>>;

#[derive(Clone)]
pub struct WasmHost {
    engine: Engine,
    linker: Arc<Linker<HostState>>,
    cache: PreCache,
}

impl WasmHost {
    pub fn new(cache_dir: Option<&Path>) -> Result<Self> {
        let mut config = Config::new();
        config.consume_fuel(true);
        let dir = cache_dir
            .map(PathBuf::from)
            .unwrap_or_else(|| std::env::temp_dir().join("acloud-wasm-cache"));
        if std::fs::create_dir_all(&dir).is_ok() {
            let mut cache_cfg = CacheConfig::new();
            cache_cfg.with_directory(&dir);
            if let Ok(cache) = Cache::new(cache_cfg) {
                config.cache(Some(cache));
            }
        }
        let mut pooling = PoolingAllocationConfig::new();
        pooling
            .total_core_instances(64)
            .total_memories(64)
            .total_tables(64)
            .max_memory_size(MAX_MEMORY_BYTES);
        let mut pooled_config = config.clone();
        pooled_config.allocation_strategy(InstanceAllocationStrategy::Pooling(pooling));
        let engine = Engine::new(&pooled_config)
            .or_else(|_| Engine::new(&config))
            .map_err(|error| PluginError::Runtime(format!("wasmtime engine init: {error}")))?;
        let linker = build_linker(&engine)?;
        Ok(Self {
            engine,
            linker: Arc::new(linker),
            cache: Arc::new(RwLock::new(HashMap::new())),
        })
    }

    pub fn warm(&self, plugin_id: &str, sha256: &str, wasm_bytes: &[u8]) -> Result<()> {
        let _ = self.compile_and_cache(plugin_id, sha256, wasm_bytes)?;
        Ok(())
    }

    fn compile_and_cache(
        &self,
        plugin_id: &str,
        sha256: &str,
        wasm_bytes: &[u8],
    ) -> Result<Arc<InstancePre<HostState>>> {
        let key = (plugin_id.to_owned(), sha256.to_owned());
        if let Ok(guard) = self.cache.read()
            && let Some(found) = guard.get(&key)
        {
            return Ok(Arc::clone(found));
        }
        let module = Module::new(&self.engine, wasm_bytes)
            .map_err(|error| PluginError::Runtime(format!("wasm compile failed: {error}")))?;
        let pre = Arc::new(
            self.linker
                .instantiate_pre(&module)
                .map_err(|error| PluginError::Runtime(format!("wasm pre-instantiate: {error}")))?,
        );
        if let Ok(mut guard) = self.cache.write() {
            guard.retain(|(id, _), _| id != plugin_id);
            guard.insert(key, Arc::clone(&pre));
        }
        Ok(pre)
    }

    pub fn evict(&self, plugin_id: &str) {
        if let Ok(mut guard) = self.cache.write() {
            guard.retain(|(id, _), _| id != plugin_id);
        }
    }

    pub fn is_cached(&self, plugin_id: &str, sha256: &str) -> bool {
        self.cache
            .read()
            .ok()
            .is_some_and(|guard| guard.contains_key(&(plugin_id.to_owned(), sha256.to_owned())))
    }

    pub fn health(
        &self,
        plugin_id: &str,
        sha256: &str,
        wasm_bytes: &[u8],
        fuel: u64,
    ) -> Result<bool> {
        let pre = self.compile_and_cache(plugin_id, sha256, wasm_bytes)?;
        let mut store = self.new_store(plugin_id, fuel, None)?;
        let instance = pre
            .instantiate(&mut store)
            .map_err(|error| map_wasm_error(&error))?;
        let Ok(func) = instance.get_typed_func::<(), i32>(&mut store, "acloud_health") else {
            return Ok(true);
        };
        let code = func
            .call(&mut store, ())
            .map_err(|error| map_wasm_error(&error))?;
        Ok(code == 0 || code == 1)
    }

    pub fn call_action(
        &self,
        plugin_id: &str,
        sha256: &str,
        wasm_bytes: &[u8],
        action: &str,
        payload: &Value,
        fuel: u64,
    ) -> Result<Value> {
        self.call_with(WasmCall {
            plugin_id,
            sha256,
            wasm_bytes,
            action,
            payload,
            fuel,
            bridge: None,
        })
    }

    pub fn call_with(&self, call_req: WasmCall<'_>) -> Result<Value> {
        let pre =
            self.compile_and_cache(call_req.plugin_id, call_req.sha256, call_req.wasm_bytes)?;
        let mut store = self.new_store(call_req.plugin_id, call_req.fuel, call_req.bridge)?;
        let instance = pre
            .instantiate(&mut store)
            .map_err(|error| map_wasm_error(&error))?;
        let memory = instance
            .get_memory(&mut store, "memory")
            .ok_or_else(|| PluginError::Runtime("wasm module exports no memory".to_owned()))?;
        let alloc = instance
            .get_typed_func::<i32, i32>(&mut store, "acloud_alloc")
            .map_err(|_| PluginError::Runtime("missing export `acloud_alloc`".to_owned()))?;
        let call = instance
            .get_typed_func::<(i32, i32, i32, i32), i64>(&mut store, "acloud_call")
            .map_err(|_| PluginError::Runtime("missing export `acloud_call`".to_owned()))?;
        let action_bytes = call_req.action.as_bytes();
        let payload_bytes = serde_json::to_vec(call_req.payload)
            .map_err(|error| PluginError::Runtime(error.to_string()))?;
        let (act_ptr, act_len) = write_guest(&mut store, &memory, &alloc, action_bytes)?;
        let (pay_ptr, pay_len) = write_guest(&mut store, &memory, &alloc, &payload_bytes)?;
        let packed = call
            .call(&mut store, (act_ptr, act_len, pay_ptr, pay_len))
            .map_err(|error| map_wasm_error(&error))?;
        read_guest_json(&store, &memory, packed)
    }

    fn new_store(
        &self,
        plugin_id: &str,
        fuel: u64,
        bridge: Option<HostBridge>,
    ) -> Result<Store<HostState>> {
        let limits = StoreLimitsBuilder::new()
            .memory_size(MAX_MEMORY_BYTES)
            .instances(4)
            .tables(8)
            .build();
        let mut store = Store::new(
            &self.engine,
            HostState {
                plugin_id: plugin_id.to_owned(),
                limits,
                bridge,
            },
        );
        store.limiter(|state| &mut state.limits);
        store
            .set_fuel(fuel)
            .map_err(|error| PluginError::Runtime(error.to_string()))?;
        Ok(store)
    }
}

fn build_linker(engine: &Engine) -> Result<Linker<HostState>> {
    let mut linker = Linker::new(engine);
    linker
        .func_wrap(
            "env",
            "acloud_log",
            |mut caller: wasmtime::Caller<'_, HostState>, ptr: i32, len: i32| {
                if let Some(wasmtime::Extern::Memory(mem)) = caller.get_export("memory")
                    && let (Ok(offset), Ok(size)) = (usize::try_from(ptr), usize::try_from(len))
                    && size <= 4096
                {
                    let mut buf = vec![0_u8; size];
                    if mem.read(&caller, offset, &mut buf).is_ok() {
                        let msg = String::from_utf8_lossy(&buf);
                        tracing::info!(plugin = %caller.data().plugin_id, "{msg}");
                    }
                }
            },
        )
        .map_err(|error| PluginError::Runtime(format!("linker setup: {error}")))?;
    linker
        .func_wrap(
            "env",
            "acloud_host_call",
            |mut caller: wasmtime::Caller<'_, HostState>,
             op_ptr: i32,
             op_len: i32,
             req_ptr: i32,
             req_len: i32|
             -> i64 {
                let bridge = caller.data().bridge.clone();
                run_trampoline(&mut caller, bridge, op_ptr, op_len, req_ptr, req_len)
            },
        )
        .map_err(|error| PluginError::Runtime(format!("linker host_call setup: {error}")))?;
    Ok(linker)
}

fn write_guest(
    store: &mut Store<HostState>,
    memory: &wasmtime::Memory,
    alloc: &wasmtime::TypedFunc<i32, i32>,
    bytes: &[u8],
) -> Result<(i32, i32)> {
    let len = i32::try_from(bytes.len())
        .map_err(|_| PluginError::Runtime("input exceeds i32 size".to_owned()))?;
    let ptr = alloc
        .call(&mut *store, len)
        .map_err(|error| map_wasm_error(&error))?;
    let offset = usize::try_from(ptr)
        .map_err(|_| PluginError::Runtime("guest returned negative pointer".to_owned()))?;
    memory
        .write(&mut *store, offset, bytes)
        .map_err(|error| PluginError::Runtime(format!("guest memory write failed: {error}")))?;
    Ok((ptr, len))
}

fn read_guest_json(
    store: &Store<HostState>,
    memory: &wasmtime::Memory,
    packed: i64,
) -> Result<Value> {
    let raw = packed.cast_unsigned();
    let ptr = usize::try_from(raw >> 32).unwrap_or(0);
    let len = usize::try_from(raw & 0xffff_ffff).unwrap_or(0);
    if len == 0 {
        return Ok(Value::Null);
    }
    if len > MAX_OUTPUT_BYTES {
        return Err(PluginError::Runtime(
            "plugin output exceeded 2 MiB limit".to_owned(),
        ));
    }
    let mut buf = vec![0_u8; len];
    memory
        .read(store, ptr, &mut buf)
        .map_err(|error| PluginError::Runtime(format!("guest memory read failed: {error}")))?;
    serde_json::from_slice(&buf)
        .map_err(|error| PluginError::Runtime(format!("invalid JSON from plugin: {error}")))
}

fn map_wasm_error(error: &wasmtime::Error) -> PluginError {
    if let Some(trap) = error.downcast_ref::<Trap>()
        && *trap == Trap::OutOfFuel
    {
        return PluginError::FuelExhausted;
    }
    PluginError::Runtime(error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    const ECHO_WAT: &str = r#"
(module
  (memory (export "memory") 1)
  (global $bump (mut i32) (i32.const 1024))
  (data (i32.const 64) "{\"status\":\"pong\"}")
  (func (export "acloud_health") (result i32)
    (i32.const 1))
  (func (export "acloud_alloc") (param $n i32) (result i32)
    (local $p i32)
    (local.set $p (global.get $bump))
    (global.set $bump (i32.add (local.get $p) (local.get $n)))
    (local.get $p))
  (func (export "acloud_call") (param i32 i32 i32 i32) (result i64)
    (i64.or
      (i64.shl (i64.const 64) (i64.const 32))
      (i64.const 17)))
)
"#;

    const LOOP_WAT: &str = r#"
(module
  (memory (export "memory") 1)
  (func (export "acloud_alloc") (param i32) (result i32) (i32.const 64))
  (func (export "acloud_call") (param i32 i32 i32 i32) (result i64)
    (loop $inf (br $inf))
    (i64.const 0))
)
"#;

    #[test]
    fn executes_valid_wasm_and_kills_infinite_loop_by_fuel() {
        let dir = tempfile::tempdir().ok();
        let host = WasmHost::new(dir.as_ref().map(|d| d.path()));
        assert!(host.is_ok());
        if let Ok(host) = host {
            let echo_wasm = wat::parse_str(ECHO_WAT);
            assert!(echo_wasm.is_ok());
            if let Ok(wasm) = echo_wasm {
                let first = host.call_action(
                    "echo",
                    "sha-echo",
                    &wasm,
                    "ping",
                    &serde_json::json!({}),
                    DEFAULT_FUEL,
                );
                assert_eq!(first.ok(), Some(serde_json::json!({"status": "pong"})));
                assert!(host.is_cached("echo", "sha-echo"));
            }

            let loop_wasm = wat::parse_str(LOOP_WAT);
            assert!(loop_wasm.is_ok());
            if let Ok(wasm) = loop_wasm {
                let res = host.call_action(
                    "looper",
                    "sha-loop",
                    &wasm,
                    "spin",
                    &serde_json::json!({}),
                    50_000,
                );
                assert!(matches!(res, Err(PluginError::FuelExhausted)));
            }
        }
    }
}
