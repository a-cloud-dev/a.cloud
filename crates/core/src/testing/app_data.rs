use sqlx::PgPool;

use crate::Result;
use crate::capabilities::APP_DATA;

const OUTLIVES_REMOVAL: &str = "WITH RECURSIVE gone(table_id) AS (
        SELECT c.oid FROM pg_class c
        WHERE c.relnamespace = 'public'::regnamespace AND c.relname = ANY($1)
      UNION
        SELECT k.conrelid FROM pg_constraint k JOIN gone g ON k.confrelid = g.table_id
        WHERE k.contype = 'f' AND k.confdeltype = 'c')
    SELECT DISTINCT c.relname::text
    FROM pg_class c
    JOIN pg_attribute a ON a.attrelid = c.oid AND NOT a.attisdropped
    WHERE c.relnamespace = 'public'::regnamespace AND c.relkind IN ('r', 'p')
      AND a.attname IN ('plugin_id', 'app', 'consumer', 'provider')
      AND c.oid NOT IN (SELECT table_id FROM gone)
    ORDER BY 1";
const GONE_OTHERWISE: [&str; 4] = [
    "plugins",
    "plugin_sql_schemas",
    "plugin_component_generations",
    "plugin_component_members",
];
const NOT_THE_APPS: [&str; 1] = ["plugin_artwork"];

pub async fn tables_that_outlive_deletion(db: &PgPool) -> Result<Vec<String>> {
    let deleted = APP_DATA.iter().filter_map(|statement| {
        let table = statement.strip_prefix("DELETE FROM ")?;
        table.split_whitespace().next()
    });
    let gone: Vec<&str> = deleted.chain(GONE_OTHERWISE).collect();
    let left: Vec<String> = sqlx::query_scalar(OUTLIVES_REMOVAL)
        .bind(gone)
        .fetch_all(db)
        .await?;
    Ok(left
        .into_iter()
        .filter(|table| !NOT_THE_APPS.contains(&table.as_str()))
        .collect())
}
