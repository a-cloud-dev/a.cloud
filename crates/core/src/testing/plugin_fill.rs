use serde_json::Value;
use sqlx::PgPool;

use crate::Result;

const READABLE: &str = include_str!("../../sql/plugins/readable_entries.sql");

pub const ISSUES_SCHEMA: &str = "CREATE TABLE issues (tenant text NOT NULL, id bigint NOT NULL,
        project text NOT NULL, title text NOT NULL, PRIMARY KEY (tenant, id));
    CREATE INDEX issues_project ON issues (tenant, project, id);
    CREATE TABLE memberships (tenant text NOT NULL, project text NOT NULL,
        PRIMARY KEY (tenant, project))";

pub const ISSUES_BY_IDS: &str = "SELECT id, title FROM issues
    WHERE project IN (SELECT jsonb_array_elements_text($1::jsonb))
    ORDER BY id DESC LIMIT 50";

pub const ISSUES_BY_MEMBERSHIP: &str = "SELECT id, title FROM issues
    WHERE project IN (SELECT project FROM memberships)
    ORDER BY id DESC LIMIT 50";

pub struct Fill<'a> {
    pub plugin: &'a str,
    pub kind: &'a str,
    pub owner: i64,
    pub group: i64,
    pub count: i32,
}

pub async fn installed_stub(db: &PgPool, plugin: &str) -> Result<()> {
    sqlx::query(
        "INSERT INTO plugins (id, version, runtime, manifest_json, installed_at, updated_at)
         VALUES ($1, '1.0.0', 'component', jsonb_build_object('name', $1), 0, 0)
         ON CONFLICT (id) DO NOTHING",
    )
    .bind(plugin)
    .execute(db)
    .await?;
    Ok(())
}

pub async fn fill_resources(db: &PgPool, fill: &Fill<'_>) -> Result<()> {
    sqlx::query(
        "INSERT INTO plugin_resources
         (tenant, plugin_id, kind, resource_id, owner_id, shared, created_at)
         SELECT 'main', $1, $2, 'r' || lpad(n::text, 6, '0'),
                CASE WHEN n % 2 = 0 THEN $3 END, n % 2 <> 0, 0
         FROM generate_series(1, $4) AS n",
    )
    .bind(fill.plugin)
    .bind(fill.kind)
    .bind(fill.owner)
    .bind(fill.count)
    .execute(db)
    .await?;
    sqlx::query(
        "INSERT INTO plugin_resource_shares
         (tenant, plugin_id, kind, resource_id, group_id, actions, created_at)
         SELECT tenant, plugin_id, kind, resource_id, $3, ARRAY['share', 'read', 'write'], 0
         FROM plugin_resources WHERE plugin_id = $1 AND kind = $2 AND shared",
    )
    .bind(fill.plugin)
    .bind(fill.kind)
    .bind(fill.group)
    .execute(db)
    .await?;
    sqlx::query("ANALYZE plugin_resources, plugin_resource_shares, group_members")
        .execute(db)
        .await?;
    Ok(())
}

pub async fn add_managed_resource(db: &PgPool, plugin: &str, id: &str, user: i64) -> Result<i64> {
    installed_stub(db, plugin).await?;
    let number = sqlx::query_scalar(
        "INSERT INTO plugin_resources
         (tenant, plugin_id, kind, resource_id, shared, created_at)
         VALUES ('main', $1, 'page', $2, true, 0) RETURNING number",
    )
    .bind(plugin)
    .bind(id)
    .fetch_one(db)
    .await?;
    sqlx::query(
        "INSERT INTO plugin_resource_shares
         (tenant, plugin_id, kind, resource_id, user_id, actions, created_at)
         VALUES ('main', $1, 'page', $2, $3, ARRAY['share'], 0)",
    )
    .bind(plugin)
    .bind(id)
    .bind(user)
    .execute(db)
    .await?;
    Ok(number)
}

pub async fn fill_people(db: &PgPool, count: i32, group: i64) -> Result<Vec<i64>> {
    let people: Vec<i64> = sqlx::query_scalar(
        "INSERT INTO users (username, display_name, password, created_at)
         SELECT 'filler' || n, 'Filler', '!', 0 FROM generate_series(1, $1) AS n RETURNING id",
    )
    .bind(count)
    .fetch_all(db)
    .await?;
    sqlx::query(
        "INSERT INTO group_members (group_id, user_id)
         SELECT $1, id FROM unnest($2::bigint[]) AS id WHERE id % 2 = 0",
    )
    .bind(group)
    .bind(&people)
    .execute(db)
    .await?;
    Ok(people)
}

pub async fn fill_issues(db: &PgPool, schema: &str) -> Result<()> {
    sqlx::query(&format!(
        "INSERT INTO \"{schema}\".issues (tenant, id, project, title)
         SELECT 'main', n, 'r' || lpad((n % 1000 + 1)::text, 6, '0'), 'issue ' || n
         FROM generate_series(1, 100000) AS n"
    ))
    .execute(db)
    .await?;
    sqlx::query(&format!(
        "INSERT INTO \"{schema}\".memberships (tenant, project)
         SELECT 'main', 'r' || lpad(n::text, 6, '0') FROM generate_series(1, 1000) AS n"
    ))
    .execute(db)
    .await?;
    Ok(())
}

pub async fn fill_readable(db: &PgPool, plugin: &str, owner: i64, count: i32) -> Result<()> {
    sqlx::query(
        "INSERT INTO plugin_resources (tenant, plugin_id, kind, resource_id, owner_id, created_at)
         SELECT 'main', $1, 'page', 'many' || n, $2, 0 FROM generate_series(1, $3) AS n",
    )
    .bind(plugin)
    .bind(owner)
    .bind(count)
    .execute(db)
    .await?;
    sqlx::query(
        "INSERT INTO plugin_search_entries (tenant, plugin_id, entry_id, about)
         SELECT 'main', $1, 'many' || n,
             jsonb_build_array(jsonb_build_object('kind', 'page', 'id', 'many' || n))
         FROM generate_series(1, $2) AS n",
    )
    .bind(plugin)
    .bind(count)
    .execute(db)
    .await?;
    analyze(db).await
}

pub async fn rows_touched_by_readable(db: &PgPool, user: i64) -> Result<(u64, usize)> {
    let explained = format!("EXPLAIN (ANALYZE, FORMAT JSON) {READABLE}");
    let plan: Value = sqlx::query_scalar(&explained)
        .bind(user)
        .bind(Vec::<String>::new())
        .bind(Vec::<i64>::new())
        .bind(None::<String>)
        .bind(None::<String>)
        .fetch_one(db)
        .await?;
    let found: Vec<i64> = sqlx::query_scalar(READABLE)
        .bind(user)
        .bind(Vec::<String>::new())
        .bind(Vec::<i64>::new())
        .bind(None::<String>)
        .bind(None::<String>)
        .fetch_all(db)
        .await?;
    Ok((touched(&plan[0]["Plan"]), found.len()))
}

fn touched(node: &Value) -> u64 {
    let counted: f64 = [
        "Actual Rows",
        "Rows Removed by Filter",
        "Rows Removed by Join Filter",
    ]
    .iter()
    .filter_map(|name| node[*name].as_f64())
    .sum();
    let loops = node["Actual Loops"].as_f64().unwrap_or(1.0);
    let below: u64 = node["Plans"]
        .as_array()
        .into_iter()
        .flatten()
        .map(touched)
        .sum();
    below + (counted * loops) as u64
}

pub async fn analyze(db: &PgPool) -> Result<()> {
    sqlx::query("ANALYZE").execute(db).await?;
    Ok(())
}
