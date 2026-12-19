use acloud_core::plugins::{NewEntityLink, PluginCollectionRow};
use serde_json::{Value, json};

use crate::host_api::HostBridge;

fn collection_json(row: PluginCollectionRow) -> Value {
    json!({
        "id": row.id,
        "ownerId": row.owner_id,
        "data": row.data_json,
        "createdAt": row.created_at,
        "updatedAt": row.updated_at,
    })
}

impl HostBridge {
    pub(crate) async fn collection_insert(&self, req: &Value) -> Value {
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
            .collection_insert(&self.plugin_id, collection, self.actor_user_id, &data)
            .await
        {
            Ok(row) => json!({ "ok": true, "id": row.id, "item": collection_json(row) }),
            Err(error) => json!({ "ok": false, "error": error.to_string() }),
        }
    }

    pub(crate) async fn collection_get(&self, req: &Value) -> Value {
        if self.guard.require_scope("storage:collections").is_err() {
            return json!({ "ok": false, "error": "missing scope storage:collections" });
        }
        let Some(collection) = req.get("collection").and_then(Value::as_str) else {
            return json!({ "ok": false, "error": "missing collection" });
        };
        let Some(id) = req.get("id").and_then(Value::as_i64) else {
            return json!({ "ok": false, "error": "missing id" });
        };
        match self
            .cloud
            .plugins
            .collection_get(&self.plugin_id, collection, id)
            .await
        {
            Ok(row) => json!({ "ok": true, "item": row.map(collection_json) }),
            Err(error) => json!({ "ok": false, "error": error.to_string() }),
        }
    }

    pub(crate) async fn collection_update(&self, req: &Value) -> Value {
        if self.guard.require_scope("storage:collections").is_err() {
            return json!({ "ok": false, "error": "missing scope storage:collections" });
        }
        let Some(collection) = req.get("collection").and_then(Value::as_str) else {
            return json!({ "ok": false, "error": "missing collection" });
        };
        let Some(id) = req.get("id").and_then(Value::as_i64) else {
            return json!({ "ok": false, "error": "missing id" });
        };
        let data = req.get("data").cloned().unwrap_or_else(|| json!({}));
        match self
            .cloud
            .plugins
            .collection_update(&self.plugin_id, collection, id, &data)
            .await
        {
            Ok(Some(row)) => json!({ "ok": true, "item": collection_json(row) }),
            Ok(None) => json!({ "ok": false, "error": "not_found" }),
            Err(error) => json!({ "ok": false, "error": error.to_string() }),
        }
    }

    pub(crate) async fn collection_delete(&self, req: &Value) -> Value {
        if self.guard.require_scope("storage:collections").is_err() {
            return json!({ "ok": false, "error": "missing scope storage:collections" });
        }
        let Some(collection) = req.get("collection").and_then(Value::as_str) else {
            return json!({ "ok": false, "error": "missing collection" });
        };
        let Some(id) = req.get("id").and_then(Value::as_i64) else {
            return json!({ "ok": false, "error": "missing id" });
        };
        match self
            .cloud
            .plugins
            .collection_delete(&self.plugin_id, collection, id)
            .await
        {
            Ok(deleted) => json!({ "ok": true, "deleted": deleted }),
            Err(error) => json!({ "ok": false, "error": error.to_string() }),
        }
    }

    pub(crate) async fn collection_list(&self, req: &Value) -> Value {
        if self.guard.require_scope("storage:collections").is_err() {
            return json!({ "ok": false, "error": "missing scope storage:collections" });
        }
        let Some(collection) = req.get("collection").and_then(Value::as_str) else {
            return json!({ "ok": false, "error": "missing collection" });
        };
        let limit = req.get("limit").and_then(Value::as_i64).unwrap_or(200);
        match self
            .cloud
            .plugins
            .collection_list(&self.plugin_id, collection, None, limit)
            .await
        {
            Ok(rows) => {
                let items: Vec<Value> = rows.into_iter().map(collection_json).collect();
                json!({ "ok": true, "items": items })
            }
            Err(error) => json!({ "ok": false, "error": error.to_string() }),
        }
    }

    pub(crate) async fn upsert_link(&self, req: &Value) -> Value {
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

    pub(crate) async fn list_links(&self, req: &Value) -> Value {
        if self.guard.require_scope("entity:links").is_err() {
            return json!({ "ok": false, "error": "missing scope entity:links" });
        }
        let kind = req.get("targetKind").and_then(Value::as_str).unwrap_or("");
        let ids: Vec<String> = req
            .get("targetIds")
            .and_then(Value::as_array)
            .map(|arr| {
                arr.iter()
                    .filter_map(Value::as_str)
                    .map(str::to_owned)
                    .collect()
            })
            .unwrap_or_default();
        match self.cloud.plugins.list_entity_links(kind, &ids).await {
            Ok(rows) => {
                let links: Vec<Value> = rows
                    .into_iter()
                    .filter(|row| row.plugin_id == self.plugin_id)
                    .map(|row| {
                        json!({
                            "id": row.id,
                            "targetKind": row.target_kind,
                            "targetId": row.target_id,
                            "externalKind": row.external_kind,
                            "externalId": row.external_id,
                            "title": row.title,
                            "status": row.status,
                            "tone": row.tone,
                            "url": row.url,
                            "meta": row.meta_json,
                        })
                    })
                    .collect();
                json!({ "ok": true, "links": links })
            }
            Err(error) => json!({ "ok": false, "error": error.to_string() }),
        }
    }

    pub(crate) async fn delete_link(&self, req: &Value) -> Value {
        if self.guard.require_scope("entity:links").is_err() {
            return json!({ "ok": false, "error": "missing scope entity:links" });
        }
        let Some(id) = req.get("id").and_then(Value::as_i64) else {
            return json!({ "ok": false, "error": "missing id" });
        };
        match self
            .cloud
            .plugins
            .delete_entity_link(&self.plugin_id, id)
            .await
        {
            Ok(deleted) => json!({ "ok": true, "deleted": deleted }),
            Err(error) => json!({ "ok": false, "error": error.to_string() }),
        }
    }

    pub(crate) async fn user_me(&self) -> Value {
        if self.guard.require_scope("users:read").is_err() {
            return json!({ "ok": false, "error": "missing scope users:read" });
        }
        let Some(user_id) = self.actor_user_id else {
            return json!({ "ok": true, "user": Value::Null });
        };
        match self.cloud.users.find(user_id).await {
            Ok(user) => json!({
                "ok": true,
                "user": {
                    "id": user.id,
                    "username": user.username,
                    "displayName": user.display_name,
                    "isAdmin": user.is_admin,
                }
            }),
            Err(error) => json!({ "ok": false, "error": error.to_string() }),
        }
    }

    pub(crate) async fn list_users(&self) -> Value {
        if self.guard.require_scope("users:read").is_err() {
            return json!({ "ok": false, "error": "missing scope users:read" });
        }
        match self.cloud.users.list("", 100, 0).await {
            Ok(rows) => {
                let users: Vec<Value> = rows
                    .into_iter()
                    .map(|user| {
                        json!({
                            "id": user.id,
                            "username": user.username,
                            "displayName": user.display_name,
                            "isAdmin": user.is_admin,
                        })
                    })
                    .collect();
                json!({ "ok": true, "users": users })
            }
            Err(error) => json!({ "ok": false, "error": error.to_string() }),
        }
    }

    pub(crate) async fn list_files(&self, req: &Value) -> Value {
        if self.guard.require_scope("files:read").is_err() {
            return json!({ "ok": false, "error": "missing scope files:read" });
        }
        let Some(user_id) = self.actor_user_id else {
            return json!({ "ok": true, "files": [] });
        };
        let parent_id = match req.get("parentId").and_then(Value::as_i64) {
            Some(id) => id,
            None => match self.cloud.files.root(user_id).await {
                Ok(root) => root.node.id,
                Err(error) => return json!({ "ok": false, "error": error.to_string() }),
            },
        };
        match self.cloud.files.children(user_id, parent_id).await {
            Ok(entries) => {
                let files: Vec<Value> = entries
                    .into_iter()
                    .take(100)
                    .map(|entry| {
                        json!({
                            "id": entry.node.id,
                            "name": entry.node.name,
                            "mime": entry.node.mime,
                            "isDir": entry.node.is_dir,
                            "size": entry.node.size,
                        })
                    })
                    .collect();
                json!({ "ok": true, "files": files })
            }
            Err(error) => json!({ "ok": false, "error": error.to_string() }),
        }
    }

    pub(crate) async fn emit_event(&self, req: &Value) -> Value {
        if self.guard.require_scope("events:emit").is_err() {
            return json!({ "ok": false, "error": "missing scope events:emit" });
        }
        let event_type = req
            .get("eventType")
            .and_then(Value::as_str)
            .unwrap_or("plugin.event");
        let zone = req
            .get("targetZone")
            .and_then(Value::as_str)
            .unwrap_or("public");
        let payload = req.get("payload").cloned().unwrap_or_else(|| json!({}));
        match self
            .cloud
            .plugins
            .enqueue_outbox(&self.plugin_id, zone, event_type, &payload)
            .await
        {
            Ok(id) => json!({ "ok": true, "id": id }),
            Err(error) => json!({ "ok": false, "error": error.to_string() }),
        }
    }
}
