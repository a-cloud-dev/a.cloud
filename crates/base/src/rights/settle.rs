use std::time::Duration;

use sqlx::PgPool;
use tokio::time::Instant;

use crate::Result;
use crate::transactions::begin_brief;

use super::proof::WITHDRAWN_WITHIN;
use super::raise::Raise;

const POLL: Duration = Duration::from_millis(5);
const BEHIND: &str = "SELECT node FROM plugin_rights_nodes WHERE revision < $1";
const FORGET_BEHIND: &str = "DELETE FROM plugin_rights_nodes WHERE node IN (
    SELECT node FROM plugin_rights_nodes WHERE revision < $1 FOR UPDATE SKIP LOCKED)";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Settlement {
    Confirmed,
    RanOut,
}

pub async fn settle(db: &PgPool, raise: Raise) -> Settlement {
    let ends = Instant::from_std(raise.at + WITHDRAWN_WITHIN);
    match tokio::time::timeout_at(ends, confirmed(db, raise.revision)).await {
        Ok(Ok(())) => return Settlement::Confirmed,
        Ok(Err(error)) => {
            tracing::warn!(%error, "cannot ask whether all servers know the changed rights");
            tokio::time::sleep_until(ends).await;
        }
        Err(_) => {}
    }
    let db = db.clone();
    tokio::spawn(async move { drop_silent(&db, raise.revision).await });
    Settlement::RanOut
}

pub async fn settle_newest(db: &PgPool) -> Result<Settlement> {
    let revision = sqlx::query_scalar("SELECT revision FROM plugin_rights_revision")
        .fetch_one(db)
        .await?;
    let at = std::time::Instant::now();
    Ok(settle(db, Raise { revision, at }).await)
}

async fn confirmed(db: &PgPool, revision: i64) -> Result<()> {
    while !behind(db, revision).await?.is_empty() {
        tokio::time::sleep(POLL).await;
    }
    Ok(())
}

async fn behind(db: &PgPool, revision: i64) -> Result<Vec<String>> {
    let mut tx = begin_brief(db).await?;
    let behind = sqlx::query_scalar(BEHIND)
        .bind(revision)
        .fetch_all(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(behind)
}

async fn drop_silent(db: &PgPool, revision: i64) {
    let dropped = tokio::time::timeout(WITHDRAWN_WITHIN, forget_behind(db, revision)).await;
    let is_forgotten = dropped.is_ok_and(|outcome| outcome.is_ok());
    tracing::warn!(is_forgotten, "a server did not confirm the changed rights");
}

async fn forget_behind(db: &PgPool, revision: i64) -> Result<()> {
    let mut tx = begin_brief(db).await?;
    sqlx::query(FORGET_BEHIND)
        .bind(revision)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(())
}
