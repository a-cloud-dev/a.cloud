use sqlx::PgPool;
use sqlx::postgres::{PgListener, PgNotification};

use super::CONNECT_TIMEOUT;
use crate::error::Result;

pub(crate) struct NodeListener {
    queries: PgPool,
    inner: PgListener,
}

impl NodeListener {
    pub(crate) async fn connect(queries: &PgPool, channels: &[&str]) -> Result<Self> {
        let own = acloud_base::pool::options()
            .max_connections(1)
            .acquire_timeout(CONNECT_TIMEOUT)
            .connect_lazy_with(queries.connect_options().as_ref().clone());
        let inner = tokio::select! {
            _ = queries.close_event() => return Err(sqlx::Error::PoolClosed.into()),
            connected = PgListener::connect_with(&own) => connected?,
        };
        let mut listener = Self {
            queries: queries.clone(),
            inner,
        };
        for channel in channels {
            listener.listen(channel).await?;
        }
        Ok(listener)
    }

    pub(crate) async fn listen(&mut self, channel: &str) -> Result<()> {
        Ok(self.inner.listen(channel).await?)
    }

    pub(crate) async fn listen_all(
        &mut self,
        channels: impl IntoIterator<Item = &str>,
    ) -> Result<()> {
        Ok(self.inner.listen_all(channels).await?)
    }

    pub(crate) async fn try_recv(&mut self) -> Result<Option<PgNotification>> {
        tokio::select! {
            _ = self.queries.close_event() => Err(sqlx::Error::PoolClosed.into()),
            heard = self.inner.try_recv() => Ok(heard?),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    #[sqlx::test]
    async fn closing_the_pool_ends_a_listener(db: PgPool) {
        let mut listener = NodeListener::connect(&db, &["news"]).await.unwrap();

        let ended = async { tokio::join!(listener.try_recv(), db.close()).0.is_err() };

        let patience = Duration::from_secs(3);
        assert!(tokio::time::timeout(patience, ended).await.unwrap());
    }
}
