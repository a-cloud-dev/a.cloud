use sqlx::PgPool;

use crate::Result;

const LATE: &str = "CREATE SCHEMA late;
    CREATE FUNCTION late.now() RETURNS timestamptz LANGUAGE sql STABLE
        AS 'SELECT pg_catalog.now() - interval ''1 hour''';
    CREATE FUNCTION late.clock_timestamp() RETURNS timestamptz LANGUAGE sql VOLATILE
        AS 'SELECT pg_catalog.clock_timestamp() - interval ''1 hour''';";

pub async fn an_hour_behind_this_server(db: &PgPool) -> Result<PgPool> {
    sqlx::raw_sql(LATE).execute(db).await?;
    let order = [("search_path", "late,pg_catalog,public")];
    let options = db.connect_options().as_ref().clone().options(order);
    Ok(acloud_base::pool::options().connect_with(options).await?)
}
