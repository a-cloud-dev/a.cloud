use acloud_base::Tx;
use sqlx::PgConnection;

use crate::Result;
use crate::names::StoreName;
use crate::roles::{Store, find_store, lock_shared_rights, run};

const LOGIN_ROLES: &str = "SELECT role_name FROM plugin_sql_logins WHERE plugin_id = $1";

pub async fn forget(tx: &mut Tx, app: &str) -> Result<()> {
    let connection = tx.conn().await?;
    if let Some(store) = find_store(connection, app).await? {
        drop_store(connection, app, store).await?;
    }
    Ok(())
}

async fn drop_store(connection: &mut PgConnection, app: &str, store: Store) -> Result<()> {
    let mut roles: Vec<StoreName> = sqlx::query_scalar(LOGIN_ROLES)
        .bind(app)
        .fetch_all(&mut *connection)
        .await?;
    roles.push(store.migrator_role);
    roles.push(store.owner_role);
    let mut statements = vec![format!("DROP SCHEMA \"{}\" CASCADE", store.schema_name)];
    for role in roles {
        statements.push(format!("DROP OWNED BY \"{role}\""));
        statements.push(format!("DROP ROLE \"{role}\""));
    }
    lock_shared_rights(connection).await?;
    run(connection, &statements).await?;
    sqlx::query("DELETE FROM plugin_sql_schemas WHERE plugin_id = $1")
        .bind(app)
        .execute(connection)
        .await?;
    Ok(())
}
