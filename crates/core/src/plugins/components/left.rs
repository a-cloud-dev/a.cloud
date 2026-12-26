use crate::Result;
use crate::plugins::Inventory;

const LEFT: &str = "SELECT d.plugin_id AS id, d.name, d.removed_at,
        (coalesce((SELECT sum(b.size) FROM plugin_blobs b WHERE b.plugin_id = d.plugin_id), 0)
        + coalesce((SELECT sum(pg_total_relation_size(c.oid))
            FROM plugin_sql_schemas s
            JOIN pg_namespace n ON n.nspname = s.schema_name
            JOIN pg_class c ON c.relnamespace = n.oid AND c.relkind = 'r'
            WHERE s.plugin_id = d.plugin_id), 0))::bigint AS size
    FROM plugin_data_owners d
    WHERE d.removed_at IS NOT NULL
      AND NOT EXISTS (SELECT 1 FROM plugins p WHERE p.id = d.plugin_id)
    ORDER BY d.removed_at DESC, d.plugin_id";

#[derive(Debug, sqlx::FromRow)]
pub struct LeftData {
    pub id: String,
    pub name: String,
    pub removed_at: i64,
    pub size: i64,
}

impl Inventory {
    pub async fn left_data(&self) -> Result<Vec<LeftData>> {
        Ok(sqlx::query_as(LEFT).fetch_all(&self.db).await?)
    }
}
