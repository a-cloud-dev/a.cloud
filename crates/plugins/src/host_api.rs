use acloud_core::{Cloud, files::Files, plugins::Plugins, users::Users};
use serde_json::{Value, json};
use wasmtime::{Caller, Extern};

use crate::capability::CapabilityGuard;

#[derive(Clone)]
pub struct HostBridge {
    pub(crate) plugins: Plugins,
    pub(crate) users: Users,
    pub(crate) files: Files,
    pub(crate) plugin_id: String,
    pub(crate) actor_user_id: Option<i64>,
    pub(crate) guard: CapabilityGuard,
    runtime: tokio::runtime::Handle,
}

impl HostBridge {
    /// Legacy Rust construction adapter. The bridge does not retain `cloud`.
    pub fn new(
        cloud: Cloud,
        plugin_id: String,
        actor_user_id: Option<i64>,
        guard: CapabilityGuard,
    ) -> Self {
        Self::from_services(
            cloud.plugins.clone(),
            cloud.users.clone(),
            cloud.files.clone(),
            plugin_id,
            actor_user_id,
            guard,
        )
    }

    pub(crate) fn from_services(
        plugins: Plugins,
        users: Users,
        files: Files,
        plugin_id: String,
        actor_user_id: Option<i64>,
        guard: CapabilityGuard,
    ) -> Self {
        Self {
            plugins,
            users,
            files,
            plugin_id,
            actor_user_id,
            guard,
            runtime: tokio::runtime::Handle::current(),
        }
    }

    pub fn execute(&self, op: &str, req: &Value) -> Value {
        self.runtime.block_on(self.dispatch(op, req))
    }

    async fn dispatch(&self, op: &str, req: &Value) -> Value {
        if let Some(sub) = op.strip_prefix("kv.") {
            return self.dispatch_kv(sub, req).await;
        }
        if let Some(sub) = op.strip_prefix("collections.") {
            return self.dispatch_collections(sub, req).await;
        }
        if let Some(sub) = op.strip_prefix("links.") {
            return self.dispatch_links(sub, req).await;
        }
        match op {
            "users.me" => self.user_me().await,
            "users.list" => self.list_users().await,
            "files.list" => self.list_files(req).await,
            "events.emit" => self.emit_event(req).await,
            _ => json!({ "ok": false, "error": format!("unknown host op `{op}`") }),
        }
    }

    async fn dispatch_kv(&self, sub: &str, req: &Value) -> Value {
        match sub {
            "get" => self.kv_get(req).await,
            "set" => self.kv_set(req).await,
            "delete" => self.kv_delete(req).await,
            _ => json!({ "ok": false, "error": format!("unknown host op `kv.{sub}`") }),
        }
    }

    async fn dispatch_collections(&self, sub: &str, req: &Value) -> Value {
        match sub {
            "insert" => self.collection_insert(req).await,
            "get" => self.collection_get(req).await,
            "update" => self.collection_update(req).await,
            "delete" => self.collection_delete(req).await,
            "list" => self.collection_list(req).await,
            _ => json!({ "ok": false, "error": format!("unknown host op `collections.{sub}`") }),
        }
    }

    async fn dispatch_links(&self, sub: &str, req: &Value) -> Value {
        match sub {
            "upsert" => self.upsert_link(req).await,
            "list" => self.list_links(req).await,
            "delete" => self.delete_link(req).await,
            _ => json!({ "ok": false, "error": format!("unknown host op `links.{sub}`") }),
        }
    }

    pub(crate) fn require_kv(&self) -> Result<(), Value> {
        if self.guard.require_scope("storage:kv").is_ok()
            || self.guard.require_scope("storage:collections").is_ok()
        {
            return Ok(());
        }
        Err(json!({ "ok": false, "error": "missing scope storage:kv" }))
    }

    async fn kv_get(&self, req: &Value) -> Value {
        if let Err(err) = self.require_kv() {
            return err;
        }
        let ns = req
            .get("namespace")
            .and_then(Value::as_str)
            .unwrap_or("default");
        let Some(key) = req.get("key").and_then(Value::as_str) else {
            return json!({ "ok": false, "error": "missing key" });
        };
        match self.plugins.kv_get(&self.plugin_id, ns, key).await {
            Ok(value) => json!({ "ok": true, "value": value }),
            Err(error) => json!({ "ok": false, "error": error.to_string() }),
        }
    }

    async fn kv_set(&self, req: &Value) -> Value {
        if let Err(err) = self.require_kv() {
            return err;
        }
        let ns = req
            .get("namespace")
            .and_then(Value::as_str)
            .unwrap_or("default");
        let Some(key) = req.get("key").and_then(Value::as_str) else {
            return json!({ "ok": false, "error": "missing key" });
        };
        let value = req.get("value").cloned().unwrap_or(Value::Null);
        let ttl = req.get("ttlSeconds").and_then(Value::as_i64);
        match self
            .plugins
            .kv_set(&self.plugin_id, ns, key, &value, ttl)
            .await
        {
            Ok(()) => json!({ "ok": true }),
            Err(error) => json!({ "ok": false, "error": error.to_string() }),
        }
    }

    async fn kv_delete(&self, req: &Value) -> Value {
        if let Err(err) = self.require_kv() {
            return err;
        }
        let ns = req
            .get("namespace")
            .and_then(Value::as_str)
            .unwrap_or("default");
        let Some(key) = req.get("key").and_then(Value::as_str) else {
            return json!({ "ok": false, "error": "missing key" });
        };
        match self.plugins.kv_delete(&self.plugin_id, ns, key).await {
            Ok(()) => json!({ "ok": true }),
            Err(error) => json!({ "ok": false, "error": error.to_string() }),
        }
    }
}

pub(crate) fn run_trampoline<T>(
    caller: &mut Caller<'_, T>,
    bridge: Option<HostBridge>,
    op_ptr: i32,
    op_len: i32,
    req_ptr: i32,
    req_len: i32,
) -> i64 {
    let Some(Extern::Memory(memory)) = caller.get_export("memory") else {
        return 0;
    };
    let (Ok(op_off), Ok(op_sz), Ok(req_off), Ok(req_sz)) = (
        usize::try_from(op_ptr),
        usize::try_from(op_len),
        usize::try_from(req_ptr),
        usize::try_from(req_len),
    ) else {
        return 0;
    };
    if op_sz > 128 || req_sz > 512 * 1024 {
        return 0;
    }
    let mut op_buf = vec![0_u8; op_sz];
    let mut req_buf = vec![0_u8; req_sz];
    if memory.read(&*caller, op_off, &mut op_buf).is_err()
        || memory.read(&*caller, req_off, &mut req_buf).is_err()
    {
        return 0;
    }
    let op = String::from_utf8_lossy(&op_buf);
    let req: Value = serde_json::from_slice(&req_buf).unwrap_or(Value::Null);
    let response = match bridge {
        Some(active) => active.execute(&op, &req),
        None => json!({ "ok": false, "error": "host_bridge_unavailable" }),
    };
    write_trampoline_response(caller, &memory, &response)
}

fn write_trampoline_response<T>(
    caller: &mut Caller<'_, T>,
    memory: &wasmtime::Memory,
    response: &Value,
) -> i64 {
    let Ok(bytes) = serde_json::to_vec(response) else {
        return 0;
    };
    let Ok(out_len) = i32::try_from(bytes.len()) else {
        return 0;
    };
    let Some(Extern::Func(alloc_fn)) = caller.get_export("acloud_alloc") else {
        return 0;
    };
    let Ok(alloc) = alloc_fn.typed::<i32, i32>(&*caller) else {
        return 0;
    };
    let Ok(out_ptr) = alloc.call(&mut *caller, out_len) else {
        return 0;
    };
    let Ok(out_off) = usize::try_from(out_ptr) else {
        return 0;
    };
    if memory.write(&mut *caller, out_off, &bytes).is_err() {
        return 0;
    }
    let packed = (u64::from(out_ptr.cast_unsigned()) << 32) | u64::from(out_len.cast_unsigned());
    packed.cast_signed()
}
