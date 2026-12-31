use std::collections::BTreeMap;

use acloud_base::audit::append;
use acloud_base::notices::{Notice, notify};
use acloud_base::secret::unix_now;
use acloud_base::{Error, Result, Tx};
use acloud_people::{Administrator, By};
use serde_json::Value;
use sqlx::PgConnection;
use sqlx::types::Json;

use super::DEFAULT_COMPONENT_SCOPE;
use super::artifacts::{ComponentStaging, set_desired_on};
use super::door::enter;
use super::error::ComponentError;
use super::installed::shown_name_in;
use super::resolve::ArtifactRef;

const MEET: &str = include_str!("../sql/meet_withdrawals.sql");
const FORGET_LIFTED: &str = include_str!("../sql/forget_lifted_withdrawals.sql");
const IN_PLACE: &str = "SELECT EXISTS (SELECT FROM plugin_component_scopes s
    JOIN plugin_component_members m ON (m.scope, m.generation) = (s.scope, s.active_generation)
    WHERE (s.scope, m.plugin_id, m.digest) = ($1, $2, $3))";
const NEWLY_WITHDRAWN: &str = include_str!("../sql/newly_withdrawn.sql");

pub type Reasons = BTreeMap<String, String>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Withdrawal {
    pub app: String,
    pub version: Option<String>,
    pub stops: bool,
    pub reasons: Reasons,
}

#[derive(Clone, Debug, sqlx::FromRow)]
pub struct Withdrawn {
    registry_id: String,
    plugin_id: String,
    version: String,
}

impl Withdrawn {
    pub fn covers(&self, registry: &str, app: &str, version: &str) -> bool {
        self.registry_id == registry
            && self.plugin_id == app
            && (self.version.is_empty() || self.version == version)
    }
}

#[derive(Clone, Debug, sqlx::FromRow)]
pub struct InEffect {
    pub version: String,
    pub stops: bool,
    pub reasons: Json<Reasons>,
    pub is_overruled: bool,
}

#[derive(sqlx::FromRow)]
struct Met {
    plugin_id: String,
    version: String,
    stops: bool,
    reasons: Json<Reasons>,
    manifest_json: Value,
    registry: String,
}

pub async fn withdrawn(c: &mut PgConnection) -> Result<Vec<Withdrawn>> {
    Ok(
        sqlx::query_as("SELECT registry_id, plugin_id, version FROM plugin_withdrawals")
            .fetch_all(c)
            .await?,
    )
}

pub async fn in_effect(c: &mut PgConnection, plugin: &str) -> Result<Option<InEffect>> {
    Ok(sqlx::query_as(
        "SELECT e.version, e.stops, e.reasons, EXISTS (
             SELECT FROM plugin_withdrawals_met m
             WHERE (m.plugin_id, m.version, m.stops) = (e.plugin_id, e.version, e.stops)
               AND m.overruled_at IS NOT NULL) AS is_overruled
         FROM plugin_withdrawals_in_effect e WHERE e.plugin_id = $1",
    )
    .bind(plugin)
    .fetch_optional(c)
    .await?)
}

pub async fn overrule(
    tx: &mut Tx,
    (plugin, version): (&str, &str),
    by: &By<'_>,
) -> std::result::Result<(), ComponentError> {
    let By::Person(..) = by else {
        return Err(Error::Forbidden.into());
    };
    let c = tx.conn().await?;
    let operator = enter(c, plugin, by).await?.by;
    let version: Option<String> = sqlx::query_scalar(
        "INSERT INTO plugin_withdrawals_met AS m
             (plugin_id, version, stops, reasons, met_at, overruled_at, overruled_by)
         SELECT plugin_id, version, stops, reasons, $2, $2, $3 FROM plugin_withdrawals_in_effect
         WHERE plugin_id = $1 AND version = $4 AND stops
         ON CONFLICT (plugin_id, version, stops) DO UPDATE
             SET overruled_at = excluded.overruled_at, overruled_by = excluded.overruled_by
             WHERE m.overruled_at IS NULL
         RETURNING version",
    )
    .bind(plugin)
    .bind(unix_now())
    .bind(operator.id())
    .bind(version)
    .fetch_optional(&mut *c)
    .await?;
    let Some(version) = version else {
        return Ok(());
    };
    let event = operator
        .event("admin.app.overrule")
        .about("app", plugin, plugin)
        .with(BTreeMap::from([("version".to_owned(), version)]));
    Ok(append(c, &[event]).await?)
}

pub(super) async fn refuse_start(
    c: &mut PgConnection,
    plugin: &str,
) -> std::result::Result<(), ComponentError> {
    let found = in_effect(c, plugin).await?;
    let is_stopped = found.is_some_and(|found| found.stops && !found.is_overruled);
    if is_stopped {
        return Err(ComponentError::Withdrawn {
            plugin: plugin.to_owned(),
        });
    }
    Ok(())
}

pub(super) async fn refuse_offered(
    c: &mut PgConnection,
    staging: &ComponentStaging<'_>,
) -> std::result::Result<(), ComponentError> {
    let artifact = staging.artifact;
    let covers = |one: &Withdrawn| {
        staging
            .registry_id
            .is_some_and(|from| one.covers(from, artifact.plugin_id, artifact.version))
    };
    if !withdrawn(c).await?.iter().any(covers) {
        return Ok(());
    }
    let is_in_place: bool = sqlx::query_scalar(IN_PLACE)
        .bind(DEFAULT_COMPONENT_SCOPE)
        .bind(artifact.plugin_id)
        .bind(artifact.digest)
        .fetch_one(&mut *c)
        .await?;
    if is_in_place {
        return refuse_start(c, artifact.plugin_id).await;
    }
    Err(ComponentError::Withdrawn {
        plugin: artifact.plugin_id.to_owned(),
    })
}

pub(super) async fn refuse_new(
    c: &mut PgConnection,
    scope: &str,
    artifacts: &[ArtifactRef],
) -> std::result::Result<(), ComponentError> {
    let (plugins, digests): (Vec<&str>, Vec<&str>) = artifacts
        .iter()
        .map(|one| (one.plugin.as_str(), one.digest.as_str()))
        .unzip();
    let found: Option<String> = sqlx::query_scalar(NEWLY_WITHDRAWN)
        .bind(scope)
        .bind(plugins)
        .bind(digests)
        .fetch_optional(c)
        .await?;
    match found {
        Some(plugin) => Err(ComponentError::Withdrawn { plugin }),
        None => Ok(()),
    }
}

pub(super) async fn take_over(
    tx: &mut Tx,
    registry: &str,
    listed: &[Withdrawal],
    by: Administrator<'_>,
) -> Result<()> {
    let c = tx.conn().await?;
    store(c, registry, listed).await?;
    sqlx::query(FORGET_LIFTED)
        .bind(registry)
        .execute(&mut *c)
        .await?;
    let met: Vec<Met> = sqlx::query_as(MEET)
        .bind(registry)
        .bind(unix_now())
        .fetch_all(&mut *c)
        .await?;
    for one in met {
        answer(tx, &one, by).await?;
    }
    Ok(())
}

async fn store(c: &mut PgConnection, registry: &str, listed: &[Withdrawal]) -> Result<()> {
    sqlx::query("DELETE FROM plugin_withdrawals WHERE registry_id = $1")
        .bind(registry)
        .execute(&mut *c)
        .await?;
    for one in listed {
        sqlx::query(
            "INSERT INTO plugin_withdrawals AS w (registry_id, plugin_id, version, stops, reasons)
             VALUES ($1, $2, $3, $4, $5)
             ON CONFLICT (registry_id, plugin_id, version) DO UPDATE
                 SET stops = true, reasons = excluded.reasons
                 WHERE excluded.stops AND NOT w.stops",
        )
        .bind(registry)
        .bind(&one.app)
        .bind(one.version.as_deref().unwrap_or_default())
        .bind(one.stops)
        .bind(Json(&one.reasons))
        .execute(&mut *c)
        .await?;
    }
    Ok(())
}

async fn answer(tx: &mut Tx, met: &Met, by: Administrator<'_>) -> Result<()> {
    let c = tx.conn().await?;
    let plugin = met.plugin_id.as_str();
    let name = shown_name_in(&met.manifest_json, "en")
        .unwrap_or(plugin)
        .to_owned();
    if met.stops {
        set_desired_on(c, plugin, false, by).await?;
    }
    let event = by
        .event("admin.app.withdrawn")
        .about("app", plugin, &name)
        .with(BTreeMap::from([
            ("version".to_owned(), met.version.clone()),
            ("registry".to_owned(), met.registry.clone()),
            ("stopped".to_owned(), met.stops.to_string()),
        ]));
    append(c, &[event]).await?;
    let people = administrators(c).await?;
    let mut details: BTreeMap<String, String> = met.reasons.0.clone();
    details.insert("name".to_owned(), name.clone());
    details.insert("version".to_owned(), met.version.clone());
    let title = format!("{name} {} was withdrawn by its registry", met.version);
    let notice = Notice {
        app: "store",
        kind: if met.stops {
            "app_stopped"
        } else {
            "app_withdrawn"
        },
        title: &title,
        details,
        href: Some(&format!("/admin/apps/{plugin}")),
    };
    notify(tx, &people, &notice).await
}

pub(super) async fn administrators(c: &mut PgConnection) -> Result<Vec<i64>> {
    Ok(sqlx::query_scalar(
        "SELECT id FROM users
         WHERE is_admin AND NOT is_disabled AND NOT is_team AND deleted_at IS NULL ORDER BY id",
    )
    .fetch_all(c)
    .await?)
}
