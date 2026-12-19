use serde_json::Value;

use crate::error::Result;
use crate::secret::unix_now;

use super::Plugins;
use super::model::{
    NewEntityLink, PluginCollectionRow, PluginEntityLink, PluginMount, PluginOutboxEvent,
};

impl Plugins {
    pub async fn kv_get(
        &self,
        plugin_id: &str,
        namespace: &str,
        key: &str,
    ) -> Result<Option<Value>> {
        let row: Option<(Value,)> = sqlx::query_as(
            "SELECT value_json FROM plugin_kv \
             WHERE plugin_id = $1 AND namespace = $2 AND key = $3 \
               AND (expires_at IS NULL OR expires_at > $4)",
        )
        .bind(plugin_id)
        .bind(namespace)
        .bind(key)
        .bind(unix_now())
        .fetch_optional(&self.db)
        .await?;
        Ok(row.map(|(v,)| v))
    }

    pub async fn kv_set(
        &self,
        plugin_id: &str,
        namespace: &str,
        key: &str,
        value: &Value,
        ttl_seconds: Option<i64>,
    ) -> Result<()> {
        let expires_at = ttl_seconds.map(|ttl| unix_now().saturating_add(ttl));
        sqlx::query(
            "INSERT INTO plugin_kv (plugin_id, namespace, key, value_json, expires_at) \
             VALUES ($1, $2, $3, $4, $5) \
             ON CONFLICT (plugin_id, namespace, key) DO UPDATE SET \
                 value_json = excluded.value_json, \
                 expires_at = excluded.expires_at",
        )
        .bind(plugin_id)
        .bind(namespace)
        .bind(key)
        .bind(value)
        .bind(expires_at)
        .execute(&self.db)
        .await?;
        Ok(())
    }

    pub async fn kv_delete(&self, plugin_id: &str, namespace: &str, key: &str) -> Result<()> {
        sqlx::query("DELETE FROM plugin_kv WHERE plugin_id = $1 AND namespace = $2 AND key = $3")
            .bind(plugin_id)
            .bind(namespace)
            .bind(key)
            .execute(&self.db)
            .await?;
        Ok(())
    }

    pub async fn collection_insert(
        &self,
        plugin_id: &str,
        collection: &str,
        owner_id: Option<i64>,
        data_json: &Value,
    ) -> Result<PluginCollectionRow> {
        let now = unix_now();
        let row = sqlx::query_as::<_, PluginCollectionRow>(
            "INSERT INTO plugin_collections (plugin_id, collection, owner_id, data_json, created_at, updated_at) \
             VALUES ($1, $2, $3, $4, $5, $5) \
             RETURNING id, plugin_id, collection, owner_id, data_json, created_at, updated_at",
        )
        .bind(plugin_id)
        .bind(collection)
        .bind(owner_id)
        .bind(data_json)
        .bind(now)
        .fetch_one(&self.db)
        .await?;
        Ok(row)
    }

    pub async fn collection_list(
        &self,
        plugin_id: &str,
        collection: &str,
        owner_id: Option<i64>,
        limit: i64,
    ) -> Result<Vec<PluginCollectionRow>> {
        let rows = sqlx::query_as::<_, PluginCollectionRow>(
            "SELECT id, plugin_id, collection, owner_id, data_json, created_at, updated_at \
             FROM plugin_collections \
             WHERE plugin_id = $1 AND collection = $2 \
               AND ($3::BIGINT IS NULL OR owner_id = $3) \
             ORDER BY created_at DESC LIMIT $4",
        )
        .bind(plugin_id)
        .bind(collection)
        .bind(owner_id)
        .bind(limit.clamp(1, 500))
        .fetch_all(&self.db)
        .await?;
        Ok(rows)
    }

    pub async fn collection_get(
        &self,
        plugin_id: &str,
        collection: &str,
        id: i64,
    ) -> Result<Option<PluginCollectionRow>> {
        let row = sqlx::query_as::<_, PluginCollectionRow>(
            "SELECT id, plugin_id, collection, owner_id, data_json, created_at, updated_at \
             FROM plugin_collections \
             WHERE plugin_id = $1 AND collection = $2 AND id = $3",
        )
        .bind(plugin_id)
        .bind(collection)
        .bind(id)
        .fetch_optional(&self.db)
        .await?;
        Ok(row)
    }

    pub async fn collection_update(
        &self,
        plugin_id: &str,
        collection: &str,
        id: i64,
        data_json: &Value,
    ) -> Result<Option<PluginCollectionRow>> {
        let row = sqlx::query_as::<_, PluginCollectionRow>(
            "UPDATE plugin_collections \
             SET data_json = $4, updated_at = $5 \
             WHERE plugin_id = $1 AND collection = $2 AND id = $3 \
             RETURNING id, plugin_id, collection, owner_id, data_json, created_at, updated_at",
        )
        .bind(plugin_id)
        .bind(collection)
        .bind(id)
        .bind(data_json)
        .bind(unix_now())
        .fetch_optional(&self.db)
        .await?;
        Ok(row)
    }

    pub async fn collection_delete(
        &self,
        plugin_id: &str,
        collection: &str,
        id: i64,
    ) -> Result<bool> {
        let res = sqlx::query(
            "DELETE FROM plugin_collections WHERE plugin_id = $1 AND collection = $2 AND id = $3",
        )
        .bind(plugin_id)
        .bind(collection)
        .bind(id)
        .execute(&self.db)
        .await?;
        Ok(res.rows_affected() > 0)
    }

    pub async fn delete_entity_link(&self, plugin_id: &str, id: i64) -> Result<bool> {
        let res = sqlx::query("DELETE FROM plugin_entity_links WHERE plugin_id = $1 AND id = $2")
            .bind(plugin_id)
            .bind(id)
            .execute(&self.db)
            .await?;
        Ok(res.rows_affected() > 0)
    }

    pub async fn upsert_entity_link(&self, link: &NewEntityLink) -> Result<PluginEntityLink> {
        let row = sqlx::query_as::<_, PluginEntityLink>(
            "INSERT INTO plugin_entity_links \
             (plugin_id, target_kind, target_id, external_kind, external_id, \
              title, status, tone, url, meta_json, updated_at) \
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11) \
             ON CONFLICT (plugin_id, target_kind, target_id, external_kind, external_id) \
             DO UPDATE SET \
                 title = excluded.title, \
                 status = excluded.status, \
                 tone = excluded.tone, \
                 url = excluded.url, \
                 meta_json = excluded.meta_json, \
                 updated_at = excluded.updated_at \
             RETURNING id, plugin_id, target_kind, target_id, external_kind, external_id, \
                       title, status, tone, url, meta_json, updated_at",
        )
        .bind(&link.plugin_id)
        .bind(&link.target_kind)
        .bind(&link.target_id)
        .bind(&link.external_kind)
        .bind(&link.external_id)
        .bind(&link.title)
        .bind(&link.status)
        .bind(&link.tone)
        .bind(&link.url)
        .bind(&link.meta_json)
        .bind(unix_now())
        .fetch_one(&self.db)
        .await?;
        Ok(row)
    }

    pub async fn list_entity_links(
        &self,
        target_kind: &str,
        target_ids: &[String],
    ) -> Result<Vec<PluginEntityLink>> {
        if target_ids.is_empty() {
            return Ok(Vec::new());
        }
        let rows = sqlx::query_as::<_, PluginEntityLink>(
            "SELECT l.id, l.plugin_id, l.target_kind, l.target_id, l.external_kind, l.external_id, \
                    l.title, l.status, l.tone, l.url, l.meta_json, l.updated_at \
             FROM plugin_entity_links l \
             JOIN plugins p ON p.id = l.plugin_id AND p.enabled = TRUE \
             WHERE l.target_kind = $1 AND l.target_id = ANY($2) \
             ORDER BY l.updated_at DESC",
        )
        .bind(target_kind)
        .bind(target_ids)
        .fetch_all(&self.db)
        .await?;
        Ok(rows)
    }

    pub async fn list_mounts(&self, user_id: i64) -> Result<Vec<PluginMount>> {
        let rows = sqlx::query_as::<_, PluginMount>(
            "SELECT m.id, m.plugin_id, m.user_id, m.mount_key, m.display_name, m.icon, m.config_json \
             FROM plugin_mounts m \
             JOIN plugins p ON p.id = m.plugin_id AND p.enabled = TRUE \
             WHERE m.user_id IS NULL OR m.user_id = $1 \
             ORDER BY m.display_name ASC",
        )
        .bind(user_id)
        .fetch_all(&self.db)
        .await?;
        Ok(rows)
    }

    pub async fn upsert_mount(
        &self,
        plugin_id: &str,
        user_id: Option<i64>,
        mount_key: &str,
        display_name: &str,
        icon: &str,
        config_json: &Value,
    ) -> Result<PluginMount> {
        let row = sqlx::query_as::<_, PluginMount>(
            "INSERT INTO plugin_mounts (plugin_id, user_id, mount_key, display_name, icon, config_json) \
             VALUES ($1, $2, $3, $4, $5, $6) \
             ON CONFLICT (plugin_id, user_id, mount_key) DO UPDATE SET \
                 display_name = excluded.display_name, \
                 icon = excluded.icon, \
                 config_json = excluded.config_json \
             RETURNING id, plugin_id, user_id, mount_key, display_name, icon, config_json",
        )
        .bind(plugin_id)
        .bind(user_id)
        .bind(mount_key)
        .bind(display_name)
        .bind(icon)
        .bind(config_json)
        .fetch_one(&self.db)
        .await?;
        Ok(row)
    }

    pub async fn enqueue_outbox(
        &self,
        plugin_id: &str,
        target_zone: &str,
        event_type: &str,
        payload_json: &Value,
    ) -> Result<i64> {
        let (id,): (i64,) = sqlx::query_as(
            "INSERT INTO plugin_events_outbox (plugin_id, target_zone, event_type, payload_json, next_run_at) \
             VALUES ($1, $2, $3, $4, $5) RETURNING id",
        )
        .bind(plugin_id)
        .bind(target_zone)
        .bind(event_type)
        .bind(payload_json)
        .bind(unix_now())
        .fetch_one(&self.db)
        .await?;
        Ok(id)
    }

    pub async fn claim_outbox(
        &self,
        target_zone: &str,
        limit: i64,
    ) -> Result<Vec<PluginOutboxEvent>> {
        let now = unix_now();
        let rows = sqlx::query_as::<_, PluginOutboxEvent>(
            "UPDATE plugin_events_outbox \
             SET locked_at = $2, attempts = attempts + 1 \
             WHERE id IN ( \
                 SELECT id FROM plugin_events_outbox \
                 WHERE target_zone = $1 AND next_run_at <= $2 \
                   AND (locked_at IS NULL OR locked_at < $2 - 300) \
                 ORDER BY next_run_at ASC LIMIT $3 \
                 FOR UPDATE SKIP LOCKED \
             ) \
             RETURNING id, plugin_id, target_zone, event_type, payload_json, \
                       attempts, next_run_at, locked_at, last_error",
        )
        .bind(target_zone)
        .bind(now)
        .bind(limit.clamp(1, 50))
        .fetch_all(&self.db)
        .await?;
        Ok(rows)
    }

    pub async fn complete_outbox(&self, id: i64) -> Result<()> {
        sqlx::query("DELETE FROM plugin_events_outbox WHERE id = $1")
            .bind(id)
            .execute(&self.db)
            .await?;
        Ok(())
    }

    pub async fn fail_outbox(&self, id: i64, error: &str, retry_after_secs: i64) -> Result<()> {
        sqlx::query(
            "UPDATE plugin_events_outbox \
             SET locked_at = NULL, last_error = $2, next_run_at = $3 \
             WHERE id = $1",
        )
        .bind(id)
        .bind(error)
        .bind(unix_now().saturating_add(retry_after_secs))
        .execute(&self.db)
        .await?;
        Ok(())
    }
}
