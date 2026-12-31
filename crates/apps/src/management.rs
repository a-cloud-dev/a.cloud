use std::collections::BTreeMap;

use acloud_base::secret::unix_now;
use acloud_base::{Error, Tx};
use acloud_people::managers::{Ability, Reach};
use acloud_people::{Administrator, By};
use acloud_rights::audit::record_by;
use serde_json::json;
use sqlx::PgConnection;

use super::DEFAULT_COMPONENT_SCOPE;
use super::artifacts::set_desired_on;
use super::door::{Entered, Named, enter_to_adopt, found, overrule};
use super::error::ComponentError;
use super::permit::{Change, ComponentGrant, permit_on};
use super::pools::adopt_pool;
use super::resolve::ComponentEdge;
use super::runs::leave_alone;
use super::stopped::WHOLE_APP;
use super::subscriptions::{ComponentSubscription, hear_on};

const LONGEST_REASON: usize = 300;

const MANAGED: &str = "SELECT m.plugin_id AS app, m.manager_id AS manager, m.set_name,
        m.since, s.stopped_at, u.display_name AS stopped_by, s.what AS stopped_what,
        s.why AS stopped_why
    FROM plugin_management m LEFT JOIN plugin_stops s ON s.plugin_id = m.plugin_id
    LEFT JOIN users u ON u.id = s.stopped_by ORDER BY m.plugin_id";
const MANAGED_SOURCES: &str = "SELECT source_id, manager_id, set_name
    FROM plugin_source_management ORDER BY source_id";
const SOURCE: &str = "SELECT r.name, m.manager_id FROM plugin_registries r
    LEFT JOIN plugin_source_management m ON m.source_id = r.id WHERE r.id = $1";
const STOP: &str = "INSERT INTO plugin_stops (plugin_id, stopped_at, stopped_by, what, why)
    VALUES ($1, $2, $3, $4, $5) ON CONFLICT (plugin_id) DO UPDATE
    SET stopped_at = $2, stopped_by = $3, what = $4, why = $5
    WHERE plugin_stops.what <> 'app' OR excluded.what = 'app'";
const ALL_ENDED: &str = "SELECT e.plugin_id AS id, coalesce(o.name, e.plugin_id) AS name,
        FALSE AS is_source, e.manager_id AS manager, e.ended_at AS at
    FROM plugin_management_ended e LEFT JOIN plugin_data_owners o ON o.plugin_id = e.plugin_id
    WHERE e.allowed_at IS NULL
    UNION ALL SELECT e.source_id, coalesce(r.name, e.source_id), TRUE, e.manager_id, e.ended_at
    FROM plugin_source_management_ended e LEFT JOIN plugin_registries r ON r.id = e.source_id
    WHERE e.allowed_at IS NULL
    ORDER BY at DESC, is_source, id, manager";
const HAND_BACK: &str = "DELETE FROM plugin_stops WHERE plugin_id = $1";
const END: &str = "DELETE FROM plugin_management WHERE plugin_id = $1 RETURNING manager_id";
const REMEMBER_END: &str = "INSERT INTO plugin_management_ended (plugin_id, manager_id, ended_at)
    VALUES ($1, $2, $3)
    ON CONFLICT (plugin_id, manager_id) DO UPDATE SET ended_at = $3, allowed_at = NULL";
const REMEMBER_END_OF_SOURCE: &str =
    "INSERT INTO plugin_source_management_ended (source_id, manager_id, ended_at)
    VALUES ($1, $2, $3)
    ON CONFLICT (source_id, manager_id) DO UPDATE SET ended_at = $3, allowed_at = NULL";
const ALLOW_SOURCE_AGAIN: &str = "UPDATE plugin_source_management_ended SET allowed_at = $3
    WHERE source_id = $1 AND manager_id = $2 AND allowed_at IS NULL";
const ENDED_SOURCE: &str = "SELECT allowed_at IS NOT NULL FROM plugin_source_management_ended
    WHERE source_id = $1 AND manager_id = $2";
const BEGIN_SOURCE_AGAIN: &str = "DELETE FROM plugin_source_management_ended
    WHERE source_id = $1 AND manager_id = $2";
const END_POOL: &str = "DELETE FROM app_pool_management WHERE pool = $1 RETURNING manager_id";
const REMEMBER_END_OF_POOL: &str =
    "INSERT INTO app_pool_management_ended (pool, manager_id, ended_at)
    VALUES ($1, $2, $3)
    ON CONFLICT (pool, manager_id) DO UPDATE SET ended_at = $3, allowed_at = NULL";
const ALLOW_POOL_AGAIN: &str = "UPDATE app_pool_management_ended SET allowed_at = $3
    WHERE pool = $1 AND manager_id = $2 AND allowed_at IS NULL";
const POOLS_OF: &str = "SELECT pool FROM app_pool_management WHERE manager_id = $1 ORDER BY pool";
const ALLOW_AGAIN: &str = "UPDATE plugin_management_ended SET allowed_at = $3
    WHERE plugin_id = $1 AND manager_id = $2 AND allowed_at IS NULL";
const MANAGED_FROM: &str =
    "SELECT r.id AS source, coalesce(p.manifest_json ->> 'name', p.id) AS app
    FROM plugin_management m JOIN plugins p ON p.id = m.plugin_id
    JOIN plugin_component_publishers s ON s.plugin_id = p.id
    JOIN plugin_registries r ON lower(trim(r.public_key_ed25519)) = s.authority
    ORDER BY app";
const END_SOURCE: &str =
    "DELETE FROM plugin_source_management WHERE source_id = $1 RETURNING manager_id";
const APPS_OF: &str =
    "SELECT plugin_id FROM plugin_management WHERE manager_id = $1 ORDER BY plugin_id";
const SOURCES_OF: &str =
    "SELECT source_id FROM plugin_source_management WHERE manager_id = $1 ORDER BY source_id";

#[derive(Clone, Debug, PartialEq, Eq, sqlx::FromRow)]
pub struct Managed {
    pub app: String,
    pub manager: String,
    pub set_name: String,
    pub since: i64,
    pub stopped_at: Option<i64>,
    pub stopped_by: Option<String>,
    pub stopped_what: Option<String>,
    pub stopped_why: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, sqlx::FromRow)]
pub struct ManagedSource {
    pub source_id: String,
    pub manager_id: String,
    pub set_name: String,
}

pub async fn managed(c: &mut PgConnection) -> acloud_base::Result<BTreeMap<String, Managed>> {
    let rows: Vec<Managed> = sqlx::query_as(MANAGED).fetch_all(c).await?;
    Ok(rows.into_iter().map(|row| (row.app.clone(), row)).collect())
}

pub async fn managed_sources(c: &mut PgConnection) -> acloud_base::Result<Vec<ManagedSource>> {
    Ok(sqlx::query_as(MANAGED_SOURCES).fetch_all(c).await?)
}

pub async fn managed_from_sources(
    c: &mut PgConnection,
) -> acloud_base::Result<BTreeMap<String, Vec<String>>> {
    let rows: Vec<(String, String)> = sqlx::query_as(MANAGED_FROM).fetch_all(c).await?;
    let mut found: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for (source, app) in rows {
        found.entry(source).or_default().push(app);
    }
    Ok(found)
}

#[derive(Clone, Copy)]
pub enum Owned<'a> {
    App(&'a str),
    Source(&'a str),
    Pool(&'a str),
}

pub async fn adopt(tx: &mut Tx, what: Owned<'_>, by: &By<'_>) -> Result<(), ComponentError> {
    let c = tx.conn().await?;
    match what {
        Owned::App(app) => adopt_app(c, app, by).await,
        Owned::Source(source) => adopt_source(c, source, by).await,
        Owned::Pool(pool) => adopt_pool(c, pool, by).await,
    }
}

async fn adopt_app(c: &mut PgConnection, app: &str, by: &By<'_>) -> Result<(), ComponentError> {
    let (entered, reach) = enter_to_adopt(c, Ability::WriteApps, by).await?;
    if !reach.reaches(app) {
        return Err(Error::Forbidden.into());
    }
    let apps = found(c, &[app]).await?;
    let app = apps.get(app).ok_or(Error::NotFound)?;
    if app.manager_id.is_some() {
        return entered.require(c, [app.id.as_str()]).await;
    }
    entered.require_takeover(c, app).await?;
    entered.hold(c, &app.id).await?;
    let details = json!({"set": reach.set});
    record_by(c, entered.by, "component.manage", &app.id, details).await?;
    Ok(())
}

async fn adopt_source(
    c: &mut PgConnection,
    source: &str,
    by: &By<'_>,
) -> Result<(), ComponentError> {
    let (entered, reach) = enter_to_adopt(c, Ability::WriteSources, by).await?;
    let held: Option<(String, Option<String>)> = sqlx::query_as(SOURCE)
        .bind(source)
        .fetch_optional(&mut *c)
        .await?;
    let (name, manager) = held.ok_or(Error::NotFound)?;
    match manager {
        Some(manager) if manager == reach.manager => return Ok(()),
        Some(manager) => return Err(ComponentError::Managed { name, manager }),
        None => require_source_takeover(c, (source, name), (&entered, &reach)).await?,
    }
    entered.hold_source(c, source).await?;
    sqlx::query(BEGIN_SOURCE_AGAIN)
        .bind(source)
        .bind(&reach.manager)
        .execute(&mut *c)
        .await?;
    let details = json!({"set": reach.set});
    record_by(c, entered.by, "registry.manage", source, details).await?;
    Ok(())
}

async fn require_source_takeover(
    c: &mut PgConnection,
    (source, name): (&str, String),
    (entered, reach): (&Entered<'_>, &Reach),
) -> Result<(), ComponentError> {
    let ended: Option<bool> = sqlx::query_scalar(ENDED_SOURCE)
        .bind(source)
        .bind(&reach.manager)
        .fetch_optional(c)
        .await?;
    match ended {
        Some(true) => Ok(()),
        Some(false) => Err(ComponentError::NeedsAllowance { name }),
        None => entered.require_takeover_of(name),
    }
}

#[derive(Clone, Copy)]
pub enum Withdraw<'a> {
    App(&'a str),
    Permission(ComponentGrant<'a>),
    Connection(&'a ComponentEdge),
    Event(&'a ComponentSubscription),
}

impl Withdraw<'_> {
    fn of(&self) -> (&str, String) {
        match self {
            Self::App(app) => (app, WHOLE_APP.to_owned()),
            Self::Permission(grant) => {
                let resource = grant.resource.map(|one| format!(" {one}"));
                let what = format!("{}{}", grant.capability, resource.unwrap_or_default());
                (grant.plugin, what)
            }
            Self::Connection(edge) => (&edge.consumer, edge.provider.clone()),
            Self::Event(event) => (&event.consumer, event.name.clone()),
        }
    }
}

pub async fn stop(
    tx: &mut Tx,
    what: Withdraw<'_>,
    why: &str,
    by: &By<'_>,
) -> Result<(), ComponentError> {
    let why = why.trim();
    if why.is_empty() || why.chars().count() > LONGEST_REASON {
        return Err(Error::invalid("reason", "say why, in 1 to 300 characters").into());
    }
    let c = tx.conn().await?;
    let entered = overrule(c, by).await?;
    let (app, named) = what.of();
    withdraw(c, what, entered.by).await?;
    sqlx::query(STOP)
        .bind(app)
        .bind(unix_now())
        .bind(entered.by.id())
        .bind(&named)
        .bind(why)
        .execute(&mut *c)
        .await?;
    let details = json!({"what": named, "reason": why});
    record_by(c, entered.by, "component.emergency", app, details).await?;
    Ok(())
}

async fn withdraw(
    c: &mut PgConnection,
    what: Withdraw<'_>,
    by: Administrator<'_>,
) -> Result<(), ComponentError> {
    let scope = DEFAULT_COMPONENT_SCOPE;
    match what {
        Withdraw::App(app) => {
            set_desired_on(c, app, false, by).await?;
            Ok(())
        }
        Withdraw::Permission(grant) => permit_on(c, scope, Change::Revoke(grant), by).await,
        Withdraw::Connection(edge) => permit_on(c, scope, Change::Disconnect(edge), by).await,
        Withdraw::Event(event) => {
            let silent = ComponentSubscription {
                approved: false,
                ..event.clone()
            };
            hear_on(c, scope, &silent, by).await
        }
    }
}

pub async fn hand_back(tx: &mut Tx, app: &str, by: &By<'_>) -> Result<(), ComponentError> {
    let c = tx.conn().await?;
    let entered = overrule(c, by).await?;
    let done = sqlx::query(HAND_BACK).bind(app).execute(&mut *c).await?;
    if done.rows_affected() == 0 {
        return Err(Error::NotFound.into());
    }
    record_by(c, entered.by, "component.hand_back", app, json!({})).await?;
    Ok(())
}

pub async fn allow_again(
    tx: &mut Tx,
    what: Owned<'_>,
    manager: &str,
    by: &By<'_>,
) -> Result<(), ComponentError> {
    let c = tx.conn().await?;
    let entered = overrule(c, by).await?;
    let (statement, action, id) = match what {
        Owned::App(app) => (ALLOW_AGAIN, "component.allow_management", app),
        Owned::Source(source) => (ALLOW_SOURCE_AGAIN, "registry.allow_management", source),
        Owned::Pool(pool) => (ALLOW_POOL_AGAIN, "pool.allow_management", pool),
    };
    let done = sqlx::query(statement)
        .bind(id)
        .bind(manager)
        .bind(unix_now())
        .execute(&mut *c)
        .await?;
    if done.rows_affected() == 0 {
        return Err(Error::NotFound.into());
    }
    let details = json!({"manager": manager});
    record_by(c, entered.by, action, id, details).await?;
    Ok(())
}

#[derive(Clone, Debug, PartialEq, Eq, sqlx::FromRow)]
pub struct Ended {
    pub id: String,
    pub name: String,
    pub is_source: bool,
    pub manager: String,
    pub at: i64,
}

pub async fn ended_managements(c: &mut PgConnection) -> acloud_base::Result<Vec<Ended>> {
    Ok(sqlx::query_as(ALL_ENDED).fetch_all(c).await?)
}

#[derive(Clone, Copy)]
pub enum Ending<'a> {
    One(Owned<'a>),
    AllOf(&'a str),
}

pub async fn end(tx: &mut Tx, what: Ending<'_>, by: &By<'_>) -> Result<(), ComponentError> {
    let c = tx.conn().await?;
    let entered = overrule(c, by).await?;
    match what {
        Ending::One(one) => end_one(c, one, entered.by).await,
        Ending::AllOf(manager) => {
            let apps: Vec<String> = sqlx::query_scalar(APPS_OF)
                .bind(manager)
                .fetch_all(&mut *c)
                .await?;
            let sources: Vec<String> = sqlx::query_scalar(SOURCES_OF)
                .bind(manager)
                .fetch_all(&mut *c)
                .await?;
            let pools: Vec<String> = sqlx::query_scalar(POOLS_OF)
                .bind(manager)
                .fetch_all(&mut *c)
                .await?;
            for app in &apps {
                end_one(c, Owned::App(app), entered.by).await?;
            }
            for source in &sources {
                end_one(c, Owned::Source(source), entered.by).await?;
            }
            for pool in &pools {
                end_one(c, Owned::Pool(pool), entered.by).await?;
            }
            Ok(())
        }
    }
}

async fn end_one(
    c: &mut PgConnection,
    what: Owned<'_>,
    by: Administrator<'_>,
) -> Result<(), ComponentError> {
    let (statement, remember, action, id) = match what {
        Owned::App(app) => (END, REMEMBER_END, "component.end_management", app),
        Owned::Source(source) => (
            END_SOURCE,
            REMEMBER_END_OF_SOURCE,
            "registry.end_management",
            source,
        ),
        Owned::Pool(pool) => (END_POOL, REMEMBER_END_OF_POOL, "pool.end_management", pool),
    };
    let manager: Option<String> = sqlx::query_scalar(statement)
        .bind(id)
        .fetch_optional(&mut *c)
        .await?;
    let manager = manager.ok_or(Error::NotFound)?;
    sqlx::query(remember)
        .bind(id)
        .bind(&manager)
        .bind(unix_now())
        .execute(&mut *c)
        .await?;
    if let Owned::Source(source) = what {
        leave_alone(c, Named { source, key: "" }).await?;
    }
    record_by(c, by, action, id, json!({"manager": manager})).await?;
    Ok(())
}
