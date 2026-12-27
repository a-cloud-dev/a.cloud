use acloud_base::Tx;
use acloud_people::By;

use acloud_base::Result;
use sqlx::PgConnection;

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

pub async fn left_behind(c: &mut PgConnection) -> Result<Vec<LeftData>> {
    Ok(sqlx::query_as(LEFT).fetch_all(c).await?)
}

pub const FORGET: &str = "DELETE FROM plugin_data_owners
    WHERE plugin_id = $1 AND removed_at IS NOT NULL";

pub async fn forget(tx: &mut Tx, app: &str, by: &By<'_>) -> Result<()> {
    let c = tx.conn().await?;
    by.administering(c).await?;
    let forgotten = sqlx::query(FORGET).bind(app).execute(c).await?;
    if forgotten.rows_affected() == 0 {
        return Err(acloud_base::Error::NotFound);
    }
    Ok(())
}
