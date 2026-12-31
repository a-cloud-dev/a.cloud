use acloud_base::{Db, Tx};
use acloud_people::By;
use acloud_people::managers::Ability;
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
const HAS_STOPPED: &str = "SELECT EXISTS (SELECT 1 FROM plugin_set_runs
    WHERE stays IS NULL AND (server = ANY($1)
        OR begun_at < extract(epoch FROM now()) - $2))";
const STOPPED: &str = "SELECT attempt, brought FROM plugin_set_runs
    WHERE stays IS NULL AND (server = ANY($1)
        OR begun_at < extract(epoch FROM now()) - $2)
    ORDER BY attempt FOR UPDATE";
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
        return Err(ComponentError::SetIsBusy);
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
        .fetch_optional(c)
        .await?;
    let Json(brought) = brought.ok_or(ComponentError::SetIsBusy)?;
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

pub async fn give_up_runs(db: &Db, gone: &[String], by: &By<'_>) -> Result<usize, ComponentError> {
    let mut tx = db.begin();
    let c = tx.conn().await?;
    by.administering(c).await?;
    let has_stopped: bool = sqlx::query_scalar(HAS_STOPPED)
        .bind(gone)
        .bind(LONGEST_SECONDS)
        .fetch_one(&mut *c)
        .await?;
    if !has_stopped {
        return Ok(0);
    }
    overrule(c, by).await?;
    let stopped: Vec<(i64, Json<Brought>)> = sqlx::query_as(STOPPED)
        .bind(gone)
        .bind(LONGEST_SECONDS)
        .fetch_all(c)
        .await?;
    for (attempt, Json(brought)) in &stopped {
        let stays = take_back(&mut tx, brought, by).await?;
        sqlx::query(GIVE_UP)
            .bind(attempt)
            .bind(stays)
            .execute(tx.conn().await?)
            .await?;
    }
    tx.commit().await?;
    Ok(stopped.len())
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
