use sqlx::{Executor, PgConnection};

use super::gate;
use crate::capabilities::{CapabilityError, CapabilityResult};

const TABLES: &str = "SELECT c.relname::text FROM pg_class c
    JOIN pg_namespace n ON n.oid = c.relnamespace
    WHERE n.nspname = $1 AND c.relkind = 'r' ORDER BY c.relname";

const FOREIGN_OBJECTS: &str = include_str!("../../../sql/plugins/store_refused_objects.sql");
const EXPRESSIONS: &str = include_str!("../../../sql/plugins/store_expressions.sql");

const POLICY: &str = "(tenant = (SELECT acloud_plugin_host.tenant()))";

async fn tables(connection: &mut PgConnection, schema: &str) -> Result<Vec<String>, sqlx::Error> {
    sqlx::query_scalar(TABLES)
        .bind(schema)
        .fetch_all(connection)
        .await
}

pub(super) async fn open_tables(
    connection: &mut PgConnection,
    schema: &str,
) -> CapabilityResult<()> {
    for table in tables(connection, schema).await? {
        let statement = format!("ALTER TABLE \"{table}\" NO FORCE ROW LEVEL SECURITY");
        connection.execute(statement.as_str()).await?;
    }
    Ok(())
}

async fn refuse_objects(connection: &mut PgConnection, schema: &str) -> CapabilityResult<()> {
    let found: Vec<String> = sqlx::query_scalar(FOREIGN_OBJECTS)
        .bind(schema)
        .fetch_all(connection)
        .await?;
    match found.first() {
        Some(reason) => Err(CapabilityError::Invalid(format!(
            "the schema is refused: {reason}"
        ))),
        None => Ok(()),
    }
}

async fn check_expressions(connection: &mut PgConnection, schema: &str) -> CapabilityResult<()> {
    let expressions: Vec<String> = sqlx::query_scalar(EXPRESSIONS)
        .bind(schema)
        .fetch_all(connection)
        .await?;
    expressions
        .iter()
        .try_for_each(|expression| gate::expression(expression))
}

async fn has_policy(
    connection: &mut PgConnection,
    schema: &str,
    table: &str,
) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM pg_policies
         WHERE schemaname = $1 AND tablename = $2 AND policyname = 'acloud_tenant')",
    )
    .bind(schema)
    .bind(table)
    .fetch_one(connection)
    .await
}

pub(super) async fn seal_tables(
    connection: &mut PgConnection,
    schema: &str,
) -> CapabilityResult<()> {
    refuse_objects(connection, schema).await?;
    check_expressions(connection, schema).await?;
    for table in tables(connection, schema).await? {
        let mut statements = vec![
            format!(
                "ALTER TABLE \"{table}\" ALTER COLUMN tenant \
                 SET DEFAULT acloud_plugin_host.tenant()"
            ),
            format!("ALTER TABLE \"{table}\" ENABLE ROW LEVEL SECURITY"),
            format!("ALTER TABLE \"{table}\" FORCE ROW LEVEL SECURITY"),
        ];
        if !has_policy(connection, schema, &table).await? {
            statements.push(format!(
                "CREATE POLICY acloud_tenant ON \"{table}\" USING {POLICY} WITH CHECK {POLICY}"
            ));
        }
        for statement in statements {
            connection.execute(statement.as_str()).await?;
        }
    }
    Ok(())
}
