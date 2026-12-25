use sqlx::pool::PoolConnection;
use sqlx::{PgConnection, PgPool, PgTransaction, Postgres};

use crate::{Result, unmoved};

#[derive(Clone, Debug)]
pub struct Db {
    pool: PgPool,
}

impl Db {
    pub const fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    pub async fn connection(&self) -> Result<PoolConnection<Postgres>> {
        Ok(self.pool.acquire().await?)
    }

    pub fn begin(&self) -> Tx {
        Tx {
            db: self.clone(),
            open: None,
        }
    }
}

pub struct Tx {
    db: Db,
    open: Option<PgTransaction<'static>>,
}

impl Tx {
    pub async fn hold(&mut self, accounts: &[i64]) -> Result<()> {
        unmoved((self, accounts))
    }

    pub async fn conn(&mut self) -> Result<&mut PgConnection> {
        let open = match self.open.take() {
            Some(open) => open,
            None => opened(self.db.pool.clone()).await?,
        };
        Ok(self.open.insert(open))
    }

    pub async fn commit(self) -> Result<()> {
        match self.open {
            Some(open) => Ok(open.commit().await?),
            None => Ok(()),
        }
    }
}

async fn opened(pool: PgPool) -> Result<PgTransaction<'static>> {
    tokio::spawn(async move { pool.begin().await })
        .await
        .map_err(|stopped| sqlx::Error::Io(std::io::Error::other(stopped)))?
        .map_err(Into::into)
}
