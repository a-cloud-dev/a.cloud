use acloud_base::{Db, Tx};
use acloud_people::By;
use acloud_people::managers::Ability;
use acloud_rights::audit::record_by;
use serde_json::json;
use sqlx::PgConnection;
use sqlx::types::Json;

use super::brought::{Brought, take_back};
use super::door::{Named, overrule};
use super::error::ComponentError;

const LONGEST_SECONDS: i64 = 3600;
const BEGIN: &str = "INSERT INTO plugin_set_runs (manager_id, set_name, server, brought, begun_at)
    VALUES ($1, $2, $3, $4, extract(epoch FROM now())::bigint)
    ON CONFLICT (manager_id, set_name) DO UPDATE SET server = excluded.server,
        brought = excluded.brought, begun_at = excluded.begun_at, stays = NULL, attempt = DEFAULT
    WHERE plugin_set_runs.stays IS NOT NULL
    RETURNING attempt";
const END: &str = "DELETE FROM plugin_set_runs WHERE attempt = $1 AND stays IS NULL";
const STOPPED: &str = "SELECT attempt FROM plugin_set_runs
    WHERE stays IS NULL AND (server = ANY($1)
        OR begun_at < extract(epoch FROM now()) - $2)
    ORDER BY attempt";
const OF_A_SET: &str = "SELECT attempt FROM plugin_set_runs
    WHERE manager_id = $1 AND set_name = $2 AND stays IS NULL";
const RUNNING: &str = "SELECT manager_id AS manager, set_name AS set, begun_at FROM plugin_set_runs
    WHERE stays IS NULL ORDER BY manager_id, set_name";
const STAYS: &str = "SELECT stays FROM plugin_set_runs WHERE attempt = $1";
const OPEN: &str = "SELECT brought FROM plugin_set_runs
    WHERE attempt = $1 AND stays IS NULL FOR UPDATE";
const LEAVE_ALONE: &str = "UPDATE plugin_set_runs r SET brought = jsonb_build_object(
        'sources', (SELECT coalesce(jsonb_agg(s), '[]')
            FROM jsonb_array_elements(r.brought -> 'sources') s
            WHERE s ->> 'id' <> ALL (d.sources)),
        'trusted', (SELECT coalesce(jsonb_agg(t), '[]')
            FROM jsonb_array_elements(r.brought -> 'trusted') t
            WHERE t ->> 'source' <> ALL (d.sources) AND t ->> 'authority' <> $2))
    FROM (SELECT ARRAY(SELECT id FROM plugin_registries
        WHERE id = $1 OR lower(trim(public_key_ed25519)) = $2) AS sources) d
    WHERE r.stays IS NULL";
const GIVE_UP: &str = "UPDATE plugin_set_runs SET stays = $2 WHERE attempt = $1";
const UNFINISHED: &str = "SELECT brought, stays FROM plugin_set_runs
    WHERE manager_id = $1 AND set_name = $2";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Unfinished {
    Running,
    Stopped {
        taken_back: Vec<String>,
        stays: Vec<String>,
    },
}

pub async fn begin_run(
    tx: &mut Tx,
    (manager, set, server): (&str, &str, &str),
    brought: &Brought,
    by: &By<'_>,
) -> Result<i64, ComponentError> {
    let c = tx.conn().await?;
    by.managing(c, Ability::WriteApps).await?;
    let attempt: Option<i64> = sqlx::query_scalar(BEGIN)
        .bind(manager)
        .bind(set)
        .bind(server)
        .bind(Json(brought))
        .fetch_optional(c)
        .await?;
    attempt.ok_or(ComponentError::SetIsBusy)
}

pub async fn end_run(tx: &mut Tx, attempt: i64, by: &By<'_>) -> Result<(), ComponentError> {
    let c = tx.conn().await?;
    by.managing(c, Ability::WriteApps).await?;
    let ended = sqlx::query(END).bind(attempt).execute(c).await?;
    if ended.rows_affected() == 0 {
        return Err(ComponentError::RunGivenUp);
    }
    Ok(())
}

pub async fn undo_run(
    tx: &mut Tx,
    attempt: i64,
    by: &By<'_>,
) -> Result<Vec<String>, ComponentError> {
    let c = tx.conn().await?;
    overrule(c, by).await?;
    let brought: Option<Json<Brought>> = sqlx::query_scalar(OPEN)
        .bind(attempt)
        .fetch_optional(&mut *c)
        .await?;
    let Some(Json(brought)) = brought else {
        let stays: Option<Option<Vec<String>>> = sqlx::query_scalar(STAYS)
            .bind(attempt)
            .fetch_optional(c)
            .await?;
        return Ok(stays.flatten().unwrap_or_default());
    };
    let stays = take_back(tx, &brought, by).await?;
    end_run(tx, attempt, by).await?;
    Ok(stays)
}

pub(super) async fn leave_alone(
    c: &mut PgConnection,
    Named { source, key }: Named<'_>,
) -> acloud_base::Result<()> {
    sqlx::query(LEAVE_ALONE)
        .bind(source)
        .bind(key.trim().to_ascii_lowercase())
        .execute(c)
        .await?;
    Ok(())
}

async fn give_up(tx: &mut Tx, attempt: i64, by: &By<'_>) -> Result<bool, ComponentError> {
    let c = tx.conn().await?;
    overrule(c, by).await?;
    let brought: Option<Json<Brought>> = sqlx::query_scalar(OPEN)
        .bind(attempt)
        .fetch_optional(c)
        .await?;
    let Some(Json(brought)) = brought else {
        return Ok(false);
    };
    let stays = take_back(tx, &brought, by).await?;
    sqlx::query(GIVE_UP)
        .bind(attempt)
        .bind(stays)
        .execute(tx.conn().await?)
        .await?;
    Ok(true)
}

#[derive(Debug, Default)]
#[must_use = "a run that could not be undone is told"]
pub struct GivenUp {
    pub undone: usize,
    pub failed: Vec<(i64, ComponentError)>,
}

pub async fn give_up_runs(
    db: &Db,
    gone: &[String],
    by: &By<'_>,
) -> Result<GivenUp, ComponentError> {
    let mut tx = db.begin();
    let c = tx.conn().await?;
    by.administering(c).await?;
    let stopped: Vec<i64> = sqlx::query_scalar(STOPPED)
        .bind(gone)
        .bind(LONGEST_SECONDS)
        .fetch_all(c)
        .await?;
    drop(tx);
    let mut given_up = GivenUp::default();
    for attempt in stopped {
        match give_up_alone(db, attempt, by).await {
            Ok(is_undone) => given_up.undone += usize::from(is_undone),
            Err(error) => given_up.failed.push((attempt, error)),
        }
    }
    Ok(given_up)
}

async fn give_up_alone(db: &Db, attempt: i64, by: &By<'_>) -> Result<bool, ComponentError> {
    let mut tx = db.begin();
    let is_undone = give_up(&mut tx, attempt, by).await?;
    tx.commit().await?;
    Ok(is_undone)
}

pub async fn give_up_set(
    tx: &mut Tx,
    (manager, set): (&str, &str),
    by: &By<'_>,
) -> Result<(), ComponentError> {
    let c = tx.conn().await?;
    let entered = overrule(c, by).await?;
    let attempt: Option<i64> = sqlx::query_scalar(OF_A_SET)
        .bind(manager)
        .bind(set)
        .fetch_optional(&mut *c)
        .await?;
    let Some(attempt) = attempt else {
        return Ok(());
    };
    let details = json!({ "set": set });
    record_by(c, entered.by(), "manager.run.give_up", manager, details).await?;
    give_up(tx, attempt, by).await?;
    Ok(())
}

#[derive(Clone, Debug, PartialEq, Eq, sqlx::FromRow)]
pub struct Running {
    pub manager: String,
    pub set: String,
    pub begun_at: i64,
}

pub async fn running_sets(c: &mut PgConnection) -> acloud_base::Result<Vec<Running>> {
    Ok(sqlx::query_as(RUNNING).fetch_all(c).await?)
}

pub async fn unfinished(
    c: &mut PgConnection,
    (manager, set): (&str, &str),
) -> Result<Option<Unfinished>, ComponentError> {
    let row: Option<(Json<Brought>, Option<Vec<String>>)> = sqlx::query_as(UNFINISHED)
        .bind(manager)
        .bind(set)
        .fetch_optional(c)
        .await?;
    Ok(row.map(|(Json(brought), stays)| {
        let Some(stays) = stays else {
            return Unfinished::Running;
        };
        let names = brought.names().into_iter();
        let taken_back = names.filter(|name| !stays.contains(name)).collect();
        Unfinished::Stopped { taken_back, stays }
    }))
}
