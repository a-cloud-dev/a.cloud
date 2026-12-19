use acloud_core::Cloud;
use acloud_core::plugins::NewEntityLink;
use serde_json::{Value, json};
use wasmtime::{Caller, Extern};

use crate::capability::CapabilityGuard;

#[derive(Clone)]
pub struct HostBridge {
    cloud: Cloud,
    plugin_id: String,
    guard: CapabilityGuard,
    runtime: tokio::runtime::Handle,
}

impl HostBridge {
    pub fn new(cloud: Cloud, plugin_id: String, guard: CapabilityGuard) -> Self {
        Self {
            cloud,
            plugin_id,
            guard,
            runtime: tokio::runtime::Handle::current(),
        }
    }

    pub fn execute(&self, op: &str, req: &Value) -> Value {
        self.runtime.block_on(self.dispatch(op, req))
    }

    async fn dispatch(&self, op: &str, req: &Value) -> Value {
        match op {
            "kv.get" => self.kv_get(req).await,
            "kv.set" => self.kv_set(req).await,
            "kv.delete" => self.kv_delete(req).await,
            "collections.insert" => self.collection_insert(req).await,
            "collections.list" => self.collection_list(req).await,
            "links.upsert" => self.upsert_link(req).await,
            _ => json!({ "ok": false, "error": format!("unknown host op `{op}`") }),
        }
    }

    fn require_kv(&self) -> Result<(), Value> {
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
        match self.cloud.plugins.kv_get(&self.plugin_id, ns, key).await {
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
            .cloud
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
        match self.cloud.plugins.kv_delete(&self.plugin_id, ns, key).await {
            Ok(()) => json!({ "ok": true }),
            Err(error) => json!({ "ok": false, "error": error.to_string() }),
        }
    }

    async fn collection_insert(&self, req: &Value) -> Value {
        if self.guard.require_scope("storage:collections").is_err() {
            return json!({ "ok": false, "error": "missing scope storage:collections" });
        }
        let Some(collection) = req.get("collection").and_then(Value::as_str) else {
            return json!({ "ok": false, "error": "missing collection" });
        };
        let data = req.get("data").cloned().unwrap_or_else(|| json!({}));
        match self
            .cloud
            .plugins
            .collection_insert(&self.plugin_id, collection, None, &data)
            .await
        {
            Ok(row) => json!({ "ok": true, "id": row.id, "createdAt": row.created_at }),
            Err(error) => json!({ "ok": false, "error": error.to_string() }),
        }
    }

    async fn collection_list(&self, req: &Value) -> Value {
        if self.guard.require_scope("storage:collections").is_err() {
            return json!({ "ok": false, "error": "missing scope storage:collections" });
        }
        let Some(collection) = req.get("collection").and_then(Value::as_str) else {
            return json!({ "ok": false, "error": "missing collection" });
        };
        let limit = req.get("limit").and_then(Value::as_i64).unwrap_or(50);
        match self
            .cloud
            .plugins
            .collection_list(&self.plugin_id, collection, None, limit)
            .await
        {
            Ok(rows) => {
                let items: Vec<Value> = rows
                    .into_iter()
                    .map(|r| json!({ "id": r.id, "data": r.data_json, "createdAt": r.created_at }))
                    .collect();
                json!({ "ok": true, "items": items })
            }
            Err(error) => json!({ "ok": false, "error": error.to_string() }),
        }
    }

    async fn upsert_link(&self, req: &Value) -> Value {
        if self.guard.require_scope("entity:links").is_err()
            && self.guard.require_scope("projects:write").is_err()
        {
            return json!({ "ok": false, "error": "missing scope entity:links" });
        }
        let str_field = |k: &str| req.get(k).and_then(Value::as_str).unwrap_or("").to_owned();
        let link = NewEntityLink {
            plugin_id: self.plugin_id.clone(),
            target_kind: str_field("targetKind"),
            target_id: str_field("targetId"),
            external_kind: str_field("externalKind"),
            external_id: str_field("externalId"),
            title: str_field("title"),
            status: str_field("status"),
            tone: str_field("tone"),
            url: req.get("url").and_then(Value::as_str).map(str::to_owned),
            meta_json: req.get("meta").cloned().unwrap_or_else(|| json!({})),
        };
        match self.cloud.plugins.upsert_entity_link(&link).await {
            Ok(saved) => json!({ "ok": true, "id": saved.id }),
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
    if op_sz > 128 || req_sz > 256 * 1024 {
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
