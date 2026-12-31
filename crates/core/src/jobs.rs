use std::future::Future;

use sqlx::{Connection, PgPool};

use crate::Result;

pub(crate) const NAMESPACE: i32 = 0x6163_6c64;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Job {
    Migrations,
    StorageSweep,
    JoiningServers,
}

impl Job {
    pub(crate) const fn key(self) -> i32 {
        match self {
            Self::Migrations => 1,
            Self::StorageSweep => 2,
            Self::JoiningServers => 3,
        }
    }
}

#[derive(Clone)]
pub struct Jobs {
    db: PgPool,
}

impl Jobs {
    pub(crate) const fn new(db: PgPool) -> Self {
        Self { db }
    }

    pub async fn exclusive<F, Fut, T>(&self, job: Job, wait: bool, work: F) -> Result<Option<T>>
    where
        F: FnOnce() -> Fut,
        Fut: Future<Output = Result<T>>,
    {
        let mut own = self.db.acquire().await?.detach();
        let mut tx = own.begin().await?;
        let is_held = if wait {
            sqlx::query("SELECT pg_advisory_xact_lock($1, $2)")
                .bind(NAMESPACE)
                .bind(job.key())
                .execute(&mut *tx)
                .await?;
            true
        } else {
            sqlx::query_scalar("SELECT pg_try_advisory_xact_lock($1, $2)")
                .bind(NAMESPACE)
                .bind(job.key())
                .fetch_one(&mut *tx)
                .await?
        };
        if !is_held {
            return Ok(None);
        }
        let outcome = work().await?;
        tx.commit().await?;

        Ok(Some(outcome))
    }
}
