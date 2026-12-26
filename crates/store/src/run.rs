use futures_util::TryStreamExt;
use sqlx::postgres::PgArguments;
use sqlx::{Either, Executor, PgConnection};

use crate::Error;
use crate::Limits;
use crate::values::{Rows, columns, row};

pub(crate) enum Failure {
    Database(sqlx::Error),
    Overflow(Error),
}

impl From<sqlx::Error> for Failure {
    fn from(error: sqlx::Error) -> Self {
        Self::Database(error)
    }
}

pub(crate) async fn fetch(
    connection: &mut PgConnection,
    statement: &str,
    arguments: PgArguments,
    limits: &Limits,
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
                    return Err(Failure::Overflow(Error::Limit(format!(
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
