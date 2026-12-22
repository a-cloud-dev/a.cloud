use futures_util::TryStreamExt;
use sqlx::postgres::PgArguments;
use sqlx::{Either, Executor, PgConnection};

use super::SqlLimits;
use super::values::{Rows, columns, row};
use crate::capabilities::CapabilityError;

pub(super) enum Failure {
    Database(sqlx::Error),
    Overflow(CapabilityError),
}

impl From<sqlx::Error> for Failure {
    fn from(error: sqlx::Error) -> Self {
        Self::Database(error)
    }
}

pub(super) async fn fetch(
    connection: &mut PgConnection,
    statement: &str,
    arguments: PgArguments,
    limits: &SqlLimits,
) -> Result<Rows, Failure> {
    let query = sqlx::query_with(statement, arguments).persistent(false);
    let mut stream = connection.fetch_many(query);
    let mut found = Rows::default();
    let mut budget = limits.max_result_bytes;
    while let Some(item) = stream.try_next().await? {
        match item {
            Either::Left(done) => found.affected += done.rows_affected(),
            Either::Right(next) => {
                if found.rows.len() >= limits.max_rows {
                    return Err(Failure::Overflow(CapabilityError::Limit(format!(
                        "the result has more than {} rows",
                        limits.max_rows
                    ))));
                }
                if found.rows.is_empty() {
                    found.columns = columns(&next).map_err(Failure::Overflow)?;
                }
                let values = row(&next, &found.columns, &mut budget).map_err(Failure::Overflow)?;
                found.rows.push(values);
            }
        }
    }
    Ok(found)
}
