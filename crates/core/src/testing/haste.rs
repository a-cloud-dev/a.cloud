use sqlx::PgPool;

use crate::Result;

const ONE_STATEMENT: &str = "SELECT set_config('statement_timeout', '2s', false)";
const LASTS_LONGER: &str = "CREATE FUNCTION lasts_longer() RETURNS trigger LANGUAGE plpgsql
    AS $$ BEGIN PERFORM pg_sleep(3); RETURN NULL; END $$";

const RUNS_OUT: &str = "CREATE FUNCTION runs_out_of_time() RETURNS trigger LANGUAGE plpgsql
    AS $$ BEGIN RAISE EXCEPTION 'the time is over' USING ERRCODE = 'query_canceled'; END $$;
    CREATE TRIGGER runs_out_of_time AFTER DELETE ON users FOR EACH STATEMENT
    EXECUTE FUNCTION runs_out_of_time()";

pub async fn deleting_people_runs_out_of_time(db: &PgPool) -> Result<()> {
    sqlx::raw_sql(RUNS_OUT).execute(db).await?;
    Ok(())
}

pub async fn hurried(db: &PgPool) -> Result<PgPool> {
    let pool = acloud_base::pool::options()
        .max_connections(4)
        .after_connect(|connection, _| {
            Box::pin(async move {
                sqlx::query(ONE_STATEMENT).execute(connection).await?;
                Ok(())
            })
        })
        .connect_with((*db.connect_options()).clone())
        .await?;
    Ok(pool)
}

pub async fn lasts_longer(db: &PgPool, change: &'static str) -> Result<()> {
    let slow = format!(
        "{LASTS_LONGER};
         CREATE TRIGGER lasts_longer AFTER {change} FOR EACH STATEMENT
         EXECUTE FUNCTION lasts_longer()"
    );
    sqlx::raw_sql(&slow).execute(db).await?;
    Ok(())
}
