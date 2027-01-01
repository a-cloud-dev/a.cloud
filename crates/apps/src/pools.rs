use acloud_base::secret::unix_now;
use acloud_base::{Error, Tx};
use acloud_people::By;
use acloud_people::managers::{Ability, is_short_name};
use acloud_rights::audit::record_by;
use serde_json::json;
use sqlx::PgConnection;

use super::door::{enter, enter_pool, enter_to_adopt, found, found_pool};
use super::error::ComponentError;

pub const MOST_SERVERS: u32 = 100;

const POOLS: &str = "SELECT p.name, p.servers, m.manager_id, m.set_name,
        ARRAY(SELECT plugin_id FROM app_places WHERE pool = p.name ORDER BY plugin_id) AS apps
    FROM app_pools p LEFT JOIN app_pool_management m ON m.pool = p.name ORDER BY p.name";
const SERVERS_OF: &str = "SELECT servers FROM app_pools WHERE name = $1";
const SET: &str = "INSERT INTO app_pools (name, servers, made_at) VALUES ($1, $2, $3)
    ON CONFLICT (name) DO UPDATE SET servers = excluded.servers";
const APPS_IN: &str = "SELECT plugin_id FROM app_places WHERE pool = $1 ORDER BY plugin_id";
const REMOVE: &str = "DELETE FROM app_pools WHERE name = $1";
const PLACE_OF: &str = "SELECT pool FROM app_places WHERE plugin_id = $1";
const PLACE: &str = "INSERT INTO app_places (plugin_id, pool) VALUES ($1, $2)
    ON CONFLICT (plugin_id) DO UPDATE SET pool = excluded.pool";
const FREE: &str = "DELETE FROM app_places WHERE plugin_id = $1";

#[derive(Clone, Debug, PartialEq, Eq, sqlx::FromRow)]
pub struct Pool {
    pub name: String,
    pub servers: i32,
    pub manager_id: Option<String>,
    pub set_name: Option<String>,
    pub apps: Vec<String>,
}

#[derive(Default)]
pub struct PoolChange {
    pub set: Vec<(String, u32)>,
    pub removed: Vec<String>,
    pub placed: Vec<(String, Option<String>)>,
}

pub async fn pools(c: &mut PgConnection) -> acloud_base::Result<Vec<Pool>> {
    Ok(sqlx::query_as(POOLS).fetch_all(c).await?)
}

fn wanted_servers(pool: &str, servers: u32) -> acloud_base::Result<i32> {
    if !is_short_name(pool) {
        let rule = "use 1 to 48 lowercase letters, digits and -";
        return Err(Error::invalid("pool", rule));
    }
    i32::try_from(servers)
        .ok()
        .filter(|_| (1..=MOST_SERVERS).contains(&servers))
        .ok_or_else(|| Error::invalid("servers", format!("use 1 to {MOST_SERVERS}")))
}

pub async fn set_pool(
    tx: &mut Tx,
    pool: &str,
    servers: u32,
    by: &By<'_>,
) -> Result<(), ComponentError> {
    let servers = wanted_servers(pool, servers)?;
    let c = tx.conn().await?;
    let entered = enter_pool(c, pool, by).await?;
    let before: Option<i32> = sqlx::query_scalar(SERVERS_OF)
        .bind(pool)
        .fetch_optional(&mut *c)
        .await?;
    if before == Some(servers) {
        return Ok(());
    }
    sqlx::query(SET)
        .bind(pool)
        .bind(servers)
        .bind(unix_now())
        .execute(&mut *c)
        .await?;
    if before.is_none() {
        entered.hold_pool(c, pool).await?;
    }
    let action = before.map_or("pool.create", |_| "pool.change");
    let details = json!({"before": before, "servers": servers});
    record_by(c, entered.by, action, pool, details).await?;
    Ok(())
}

pub async fn remove_pool(tx: &mut Tx, pool: &str, by: &By<'_>) -> Result<(), ComponentError> {
    let c = tx.conn().await?;
    let entered = enter_pool(c, pool, by).await?;
    let apps: Vec<String> = sqlx::query_scalar(APPS_IN)
        .bind(pool)
        .fetch_all(&mut *c)
        .await?;
    if !apps.is_empty() {
        by.managing(c, Ability::WriteApps).await?;
        entered.require(c, apps.iter().map(String::as_str)).await?;
    }
    let done = sqlx::query(REMOVE).bind(pool).execute(&mut *c).await?;
    if done.rows_affected() == 0 {
        return Err(Error::NotFound.into());
    }
    let details = json!({"apps": apps.join(", ")});
    record_by(c, entered.by, "pool.delete", pool, details).await?;
    Ok(())
}

pub async fn place(
    tx: &mut Tx,
    app: &str,
    pool: Option<&str>,
    by: &By<'_>,
) -> Result<(), ComponentError> {
    let c = tx.conn().await?;
    by.managing(c, Ability::WritePools).await?;
    let entered = enter(c, app, by).await?;
    if !found(c, &[app]).await?.contains_key(app) {
        return Err(Error::NotFound.into());
    }
    if let Some(pool) = pool {
        entered.require_pool(c, pool).await?;
        found_pool(c, pool).await?.ok_or(Error::NotFound)?;
    }
    let before: Option<String> = sqlx::query_scalar(PLACE_OF)
        .bind(app)
        .fetch_optional(&mut *c)
        .await?;
    if before.as_deref() == pool {
        return Ok(());
    }
    match pool {
        Some(pool) => sqlx::query(PLACE).bind(app).bind(pool),
        None => sqlx::query(FREE).bind(app),
    }
    .execute(&mut *c)
    .await?;
    let details = json!({"before": before, "pool": pool});
    record_by(c, entered.by, "component.place", app, details).await?;
    Ok(())
}

pub(super) async fn adopt_pool(
    c: &mut PgConnection,
    pool: &str,
    by: &By<'_>,
) -> Result<(), ComponentError> {
    let (entered, reach) = enter_to_adopt(c, Ability::WritePools, by).await?;
    let held = found_pool(c, pool).await?.ok_or(Error::NotFound)?;
    if held.manager_id.is_some() {
        return entered.require_pool(c, pool).await;
    }
    entered.require_pool_takeover(c, pool).await?;
    entered.hold_pool(c, pool).await?;
    record_by(
        c,
        entered.by,
        "pool.manage",
        pool,
        json!({"set": reach.set}),
    )
    .await?;
    Ok(())
}
