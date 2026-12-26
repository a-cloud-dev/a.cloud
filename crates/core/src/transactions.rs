use sqlx::{PgPool, PgTransaction};

use crate::error::Result;

pub(crate) async fn begin(db: &PgPool) -> Result<PgTransaction<'static>> {
    open(db, "BEGIN").await
}

pub(crate) async fn begin_snapshot(db: &PgPool) -> Result<PgTransaction<'static>> {
    open(db, "BEGIN ISOLATION LEVEL REPEATABLE READ READ ONLY").await
}

pub(crate) async fn begin_brief(db: &PgPool) -> Result<PgTransaction<'static>> {
    open(
        db,
        "BEGIN; SET LOCAL statement_timeout = '3s';
         SET LOCAL idle_in_transaction_session_timeout = '3s'",
    )
    .await
}

pub(crate) async fn begin_brief_snapshot(db: &PgPool) -> Result<PgTransaction<'static>> {
    open(
        db,
        "BEGIN ISOLATION LEVEL REPEATABLE READ READ ONLY; SET LOCAL statement_timeout = '3s';
         SET LOCAL idle_in_transaction_session_timeout = '3s'",
    )
    .await
}

async fn open(db: &PgPool, statement: &'static str) -> Result<PgTransaction<'static>> {
    let db = db.clone();
    tokio::spawn(async move { db.begin_with(statement).await })
        .await
        .map_err(|stopped| sqlx::Error::Io(std::io::Error::other(stopped)))?
        .map_err(Into::into)
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use sqlx::PgPool;
    use sqlx::postgres::{PgConnectOptions, PgPoolOptions};

    use super::begin_snapshot;

    const ATTEMPTS: u64 = 400;

    #[sqlx::test(migrations = false)]
    async fn a_caller_that_leaves_while_a_transaction_opens_leaves_nothing_open(
        _: PgPoolOptions,
        options: PgConnectOptions,
    ) -> crate::Result<()> {
        let db: PgPool = PgPoolOptions::new()
            .max_connections(1)
            .connect_with(options)
            .await?;
        for attempt in 0..ATTEMPTS {
            let patience = Duration::from_micros(attempt * 2);
            let _ = tokio::time::timeout(patience, begin_snapshot(&db)).await;
            let is_alone: bool = sqlx::raw_sql("SELECT now() = statement_timestamp()")
                .fetch_one(&db)
                .await
                .and_then(|row| sqlx::Row::try_get(&row, 0))?;
            assert!(is_alone, "attempt {attempt}");
        }
        Ok(())
    }
}
