use acloud_base::Result;
use sqlx::PgConnection;

use crate::sql::query;

query!(TOLD, "shares/told.sql");

#[derive(Clone, Debug, PartialEq, Eq, sqlx::FromRow)]
pub struct Told {
    pub name: String,
    pub receiver: String,
}

pub async fn told(c: &mut PgConnection, share: i64) -> Result<Option<Told>> {
    let found = sqlx::query_as(TOLD.as_str()).bind(share);
    Ok(found.fetch_optional(c).await?)
}

pub async fn name_of(c: &mut PgConnection, node: i64) -> Result<Option<String>> {
    let found = sqlx::query_scalar("SELECT name FROM nodes WHERE id = $1").bind(node);
    Ok(found.fetch_optional(c).await?)
}
