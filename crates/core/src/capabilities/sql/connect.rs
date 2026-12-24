use std::time::{Duration, Instant};

use sqlx::pool::PoolConnection;
use sqlx::{Connection, Postgres};

use super::session::Held;
use super::{Login, SqlHost, errors, locked};
use crate::capabilities::{CapabilityError, CapabilityResult};

const LOOK: Duration = Duration::from_millis(1);

impl SqlHost {
    pub(super) async fn acquire(&self, plugin: &str, tenant: &str) -> CapabilityResult<Held> {
        let login = self.login(plugin, tenant).await?;
        *locked(&login.used) = Instant::now();
        let connected = async {
            let closed = |_| CapabilityError::Unavailable;
            let turn = login.turns.clone().acquire_owned().await.map_err(closed)?;
            let active = &self.inner.active;
            let permit = active.clone().acquire_owned().await.map_err(closed)?;
            let connection = self.connect(&login).await?;
            CapabilityResult::Ok((connection, [turn, permit]))
        };
        let (connection, permits) =
            tokio::time::timeout(self.inner.limits.acquire_timeout, connected)
                .await
                .map_err(|_| CapabilityError::Limit("no database connection is free".into()))??;
        Ok(Held {
            trips_before: login.bounded.trips(),
            bounded: login.bounded,
            connection,
            is_settled: false,
            _permits: permits,
        })
    }

    async fn connect(&self, login: &Login) -> CapabilityResult<PoolConnection<Postgres>> {
        if let Some(connection) = open_already(login).await {
            return Ok(connection);
        }
        let _turn = self.inner.opening.lock().await;
        loop {
            if let Some(connection) = open_already(login).await {
                return Ok(connection);
            }
            if self.open() < self.inner.limits.max_open {
                return login.pool.acquire().await.map_err(errors::map);
            }
            if !self.close_the_longest_unused().await {
                tokio::time::sleep(LOOK).await;
            }
        }
    }

    fn open(&self) -> usize {
        let pools = locked(&self.inner.pools);
        pools.values().map(|login| login.pool.size() as usize).sum()
    }

    async fn close_the_longest_unused(&self) -> bool {
        let unused = {
            let pools = locked(&self.inner.pools);
            let idle = pools.values().filter(|login| login.pool.num_idle() > 0);
            idle.min_by_key(|login| *locked(&login.used)).cloned()
        };
        let Some(connection) = unused.and_then(|login| login.pool.try_acquire()) else {
            return false;
        };
        if let Err(error) = connection.close().await {
            tracing::debug!(%error, "an unused plugin connection was already gone");
        }
        true
    }
}

async fn open_already(login: &Login) -> Option<PoolConnection<Postgres>> {
    while let Some(mut connection) = login.pool.try_acquire() {
        if connection.ping().await.is_ok() {
            return Some(connection);
        }
        connection.close_on_drop();
    }
    None
}
