use std::collections::BTreeMap;

use sqlx::PgConnection;

use super::{Users, lock_admin_set, require_an_admin};
use crate::By;
use acloud_base::audit::{Event, Outcome, append};
use acloud_base::rights::commit_rights;
use acloud_base::secret::unix_now;
use acloud_base::{Error, Result};

const SECONDS_PER_DAY: i64 = 86_400;

const ERASE: &str = include_str!("../../sql/erase.sql");

#[derive(Debug, Default)]
pub struct Purged {
    pub erased: u64,
    pub failed: Vec<(i64, Error)>,
}

#[derive(Clone, Copy)]
pub(super) enum Only {
    Any,
    Deleted,
    DeletedBefore(i64),
}

#[must_use]
pub fn expiry_cutoff(retention_days: i64) -> i64 {
    unix_now().saturating_sub(retention_days.max(1).saturating_mul(SECONDS_PER_DAY))
}

impl Users {
    pub async fn purge(&self, by: &By<'_>, id: i64) -> Result<()> {
        self.erase(by, id, Only::Deleted).await
    }

    pub async fn purge_expired(&self, retention_days: i64) -> Result<Purged> {
        let cutoff = expiry_cutoff(retention_days);
        let mut purged = Purged::default();
        for id in self.expired(cutoff).await? {
            match self.erase_expired(id, cutoff).await {
                Ok(()) => purged.erased += 1,
                Err(Error::NotFound) => {}
                Err(error) => purged.failed.push((id, error)),
            }
        }
        Ok(purged)
    }

    pub async fn expired(&self, cutoff: i64) -> Result<Vec<i64>> {
        Ok(sqlx::query_scalar(
            "SELECT id FROM users WHERE deleted_at < $1 AND NOT is_team ORDER BY deleted_at, id",
        )
        .bind(cutoff)
        .fetch_all(&self.db)
        .await?)
    }

    pub async fn erase_expired(&self, id: i64, cutoff: i64) -> Result<()> {
        let system = By::System("the period of a deleted account ended");
        self.erase(&system, id, Only::DeletedBefore(cutoff)).await
    }

    pub(super) async fn erase(&self, by: &By<'_>, id: i64, only: Only) -> Result<()> {
        let _turn = self.homes.turn(&[id]).await;
        let mut tx = self.db.begin().await?;
        sqlx::query("SELECT pg_advisory_xact_lock($1)::text")
            .bind(id)
            .fetch_one(&mut *tx)
            .await?;
        lock_admin_set(&mut tx).await?;
        by.administering(&mut tx).await?;
        let cutoff = match only {
            Only::DeletedBefore(cutoff) => Some(cutoff),
            Only::Any | Only::Deleted => None,
        };
        let username: Option<String> = sqlx::query_scalar(ERASE)
            .bind(id)
            .bind(!matches!(only, Only::Any))
            .bind(cutoff)
            .fetch_optional(&mut *tx)
            .await?;
        let username = username.ok_or(Error::NotFound)?;
        require_an_admin(&mut tx).await?;
        if cutoff.is_some() {
            record_period_end(&mut tx, id, username).await?;
        }
        commit_rights(tx).await?;
        Ok(())
    }
}

async fn record_period_end(conn: &mut PgConnection, id: i64, username: String) -> Result<()> {
    let event = Event {
        actor_id: None,
        actor_name: String::new(),
        action: "admin.user.purge".to_owned(),
        outcome: Outcome::Ok,
        object_type: "user".to_owned(),
        object_id: id.to_string(),
        object_label: username,
        ip: String::new(),
        user_agent: String::new(),
        details: BTreeMap::from([("reason".to_owned(), "retention period ended".to_owned())]),
    };
    append(conn, &[event]).await?;
    Ok(())
}
