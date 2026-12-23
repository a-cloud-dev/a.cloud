use sqlx::PgPool;
use sqlx::postgres::{PgListener, PgNotification, PgPoolOptions};

use super::CONNECT_TIMEOUT;
use crate::error::Result;

pub(crate) struct NodeListener {
    queries: PgPool,
    inner: PgListener,
}

impl NodeListener {
    pub(crate) async fn connect(queries: &PgPool, channels: &[&str]) -> Result<Self> {
        let own = PgPoolOptions::new()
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

    pub(crate) async fn recv(&mut self) -> Result<PgNotification> {
        loop {
            if let Some(heard) = self.try_recv().await? {
                return Ok(heard);
            }
        }
    }
}
