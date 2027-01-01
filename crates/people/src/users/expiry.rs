use std::collections::BTreeMap;

use super::Users;
use crate::By;
use crate::leaving::{self, MOST_ENTRIES, Steps};
use crate::sessions::end_all_and_forget_keys;
use acloud_base::audit::Event;
use acloud_base::secret::unix_now;
use acloud_base::{BEING_DELETED, Error, Result};

const SECONDS_PER_DAY: i64 = 86_400;

const CLOSE: &str = "UPDATE users SET is_disabled = TRUE
    WHERE id = $1 AND NOT is_team AND deleted_at IS NOT NULL
      AND ($2::bigint IS NULL OR deleted_at < $2)
    RETURNING username";

#[derive(Debug, Default)]
pub struct Expired {
    pub begun: u64,
    pub failed: Vec<(i64, Error)>,
}

#[must_use]
pub fn expiry_cutoff(retention_days: i64) -> i64 {
    unix_now().saturating_sub(retention_days.max(1).saturating_mul(SECONDS_PER_DAY))
}

impl Users {
    pub fn steps(&self) -> Steps<'_> {
        Steps {
            base: &self.base,
            homes: self.homes.as_ref(),
            most: MOST_ENTRIES,
        }
    }

    pub async fn purge(&self, by: &By<'_>, id: i64) -> Result<()> {
        self.begin_purge(by, id, None).await?;
        self.steps().go_on_with(id).await;
        Ok(())
    }

    pub async fn begin_expired(&self, retention_days: i64) -> Result<Expired> {
        let cutoff = expiry_cutoff(retention_days);
        let mut expired = Expired::default();
        for id in self.expired(cutoff).await? {
            match self.begin_one_expired(id, cutoff).await {
                Ok(()) => expired.begun += 1,
                Err(Error::NotFound) => {}
                Err(error) => expired.failed.push((id, error)),
            }
        }
        Ok(expired)
    }

    pub async fn expired(&self, cutoff: i64) -> Result<Vec<i64>> {
        Ok(sqlx::query_scalar(
            "SELECT id FROM users WHERE deleted_at < $1 AND NOT is_team
               AND NOT EXISTS (SELECT FROM accounts_leaving WHERE account = id)
             ORDER BY deleted_at, id",
        )
        .bind(cutoff)
        .fetch_all(&self.db)
        .await?)
    }

    pub async fn begin_one_expired(&self, id: i64, cutoff: i64) -> Result<()> {
        let system = By::System("the period of a deleted account ended");
        self.begin_purge(&system, id, Some(cutoff)).await
    }

    pub async fn begin_purge(&self, by: &By<'_>, id: i64, cutoff: Option<i64>) -> Result<()> {
        let mut tx = self.base.begin();
        let is_caught = leaving::catch(tx.conn().await?, id).await?;
        tx.hold(&[id]).await?;
        let administrator = by.administer(&mut tx).await?;
        let c = tx.conn().await?;
        let running = leaving::running(c, id).await?;
        let hand_over = running.filter(|one| one.is_hand_over());
        if hand_over.is_some_and(|one| !is_caught || !one.is_receiver_gone) {
            return Err(Error::invalid("user", BEING_DELETED));
        }
        let username: String = sqlx::query_scalar(CLOSE)
            .bind(id)
            .bind(cutoff)
            .fetch_one(&mut *c)
            .await?;
        end_all_and_forget_keys(c, id).await?;
        let event = Event {
            details: reason(cutoff),
            ..administrator.event("admin.user.purge")
        };
        let event = event.about("user", &id.to_string(), &username);
        match hand_over {
            Some(running) => {
                self.give_up_hand_over(&mut tx, (id, running), event)
                    .await?
            }
            None => leaving::begin(&mut tx, self.homes.as_ref(), id, event).await?,
        }
        tx.commit().await
    }
}

fn reason(cutoff: Option<i64>) -> BTreeMap<String, String> {
    cutoff
        .map(|_| ("reason".to_owned(), "retention period ended".to_owned()))
        .into_iter()
        .collect()
}
