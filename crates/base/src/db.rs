use sqlx::pool::PoolConnection;
use sqlx::{PgConnection, PgPool, PgTransaction, Postgres};

use crate::Result;
use crate::rights::commit_rights;
use crate::transactions::begin_snapshot;
use crate::turns::{Turn, Turns};

pub const BACKUP_LOCK: (i32, i32) = (0x6163_6c64, 3);

const LARGE_CHANGE: &str = "SET LOCAL statement_timeout = '10min'";
const HOLD: &str = "SELECT count(pg_advisory_xact_lock(account)::text)
    FROM (SELECT unnest($1::bigint[]) AS account ORDER BY account) AS sorted";

#[derive(Clone, Debug)]
pub struct Db {
    pool: PgPool,
    turns: Turns,
}

impl Db {
    pub fn new(pool: PgPool) -> Self {
        Self {
            pool,
            turns: Turns::default(),
        }
    }

    pub async fn connection(&self) -> Result<PoolConnection<Postgres>> {
        Ok(self.pool.acquire().await?)
    }

    pub async fn snapshot(&self) -> Result<Tx> {
        Ok(Tx {
            open: Some(begin_snapshot(&self.pool).await?),
            ..self.begin()
        })
    }

    pub fn begin(&self) -> Tx {
        Tx {
            open: None,
            turn: Turn::new(),
            db: self.clone(),
        }
    }
}

pub struct Tx {
    open: Option<PgTransaction<'static>>,
    turn: Turn,
    db: Db,
}

impl Tx {
    pub async fn hold(&mut self, accounts: &[i64]) -> Result<()> {
        let mut sorted = accounts.to_vec();
        sorted.sort_unstable();
        sorted.dedup();
        if self.open.is_none() && self.turn.is_empty() {
            self.turn = self.db.turns.wait(&sorted).await;
        }
        sqlx::query(HOLD)
            .bind(sorted)
            .execute(self.conn().await?)
            .await?;
        Ok(())
    }

    pub async fn hold_found(&mut self, accounts: &'static str, ids: &[i64]) -> Result<Vec<i64>> {
        let query = sqlx::query_scalar(accounts).bind(ids);
        let found: Vec<i64> = match &mut self.open {
            Some(open) => query.fetch_all(&mut **open).await?,
            None => query.fetch_all(&self.db.pool).await?,
        };
        self.hold(&found).await?;
        Ok(found)
    }

    pub async fn change_much(&mut self) -> Result<()> {
        sqlx::query(LARGE_CHANGE)
            .execute(self.conn().await?)
            .await?;
        Ok(())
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
            Some(open) => Ok(commit_rights(open).await?),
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
