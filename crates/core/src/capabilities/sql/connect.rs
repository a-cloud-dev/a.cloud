use std::future::{Future, poll_fn};
use std::pin::pin;
use std::task::Poll;
use std::time::{Duration, Instant};

use sqlx::pool::PoolConnection;
use sqlx::{Connection, Postgres};

use super::session::Held;
use super::turns::none_free;
use super::{Login, SqlHost, errors, locked};
use crate::capabilities::CapabilityResult;

const LOOK: Duration = Duration::from_millis(1);
const LOOKS_FOR_AN_OWN_ONE: usize = 5;

impl SqlHost {
    pub(super) async fn acquire(&self, plugin: &str, tenant: &str) -> CapabilityResult<Held> {
        let login = self.login(plugin, tenant).await?;
        let inner = &self.inner;
        let patience = inner.limits.acquire_timeout;
        let turn = login.turns.enter(patience).await?;
        let place = inner.active.enter(patience).await?;
        *locked(&login.used) = Instant::now();
        let connection = tokio::time::timeout(patience, self.connect(&login))
            .await
            .map_err(|_| none_free())??;
        Ok(Held {
            trips_before: login.bounded.trips(),
            bounded: login.bounded,
            connection,
            is_settled: false,
            _places: [turn, place],
        })
    }

    async fn connect(&self, login: &Login) -> CapabilityResult<PoolConnection<Postgres>> {
        let mut looks = 0;
        loop {
            if let Some(connection) = open_already(login).await {
                return Ok(connection);
            }
            let turn = self.inner.opening.lock().await;
            if self.open() < self.inner.limits.max_open {
                let counted = login.pool.size();
                let mut opening = pin!(login.pool.acquire());
                let begun = poll_fn(|context| Poll::Ready(opening.as_mut().poll(context))).await;
                if let Poll::Ready(opened) = begun {
                    return opened.map_err(errors::map);
                }
                let _until_counted = (login.pool.size() == counted).then_some(turn);
                return opening.await.map_err(errors::map);
            }
            let may_get_an_own_one = login.pool.size() > 0 && looks < LOOKS_FOR_AN_OWN_ONE;
            if may_get_an_own_one || !self.close_the_longest_unused().await {
                looks += 1;
                drop(turn);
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
