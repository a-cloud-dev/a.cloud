use sqlx::postgres::{PgConnection, PgPoolOptions};
use sqlx::{Executor, Row};

pub(crate) const IS_ALONE: &str = "SELECT now() = statement_timestamp()";

pub(crate) fn options() -> PgPoolOptions {
    PgPoolOptions::new()
        .after_release(|connection, _| Box::pin(is_outside_a_transaction(connection)))
}

async fn is_outside_a_transaction(connection: &mut PgConnection) -> sqlx::Result<bool> {
    connection.fetch_one(IS_ALONE).await?.try_get(0)
}
