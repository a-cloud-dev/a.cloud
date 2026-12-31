use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::PgConnection;
use sqlx::types::Json;

use super::{Noted, Resources};
use crate::audit::app_event;
use crate::{Call, Result};

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Change {
    pub resources: Vec<Touched>,
    pub audit: Vec<Value>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Touched {
    pub kind: String,
    pub id: String,
    pub before: Value,
    pub after: Value,
}

impl Change {
    pub fn note(&mut self, invocation: &Call, done: Noted) {
        let event = app_event(
            Some(done.user),
            done.action,
            &invocation.plugin,
            done.details,
        );
        self.audit.push(acloud_base::audit::columns(&event));
    }
}

impl Resources {
    pub async fn state_on(
        &self,
        connection: &mut PgConnection,
        invocation: &Call,
        (kind, id): (&str, &str),
    ) -> Result<Value> {
        let state: Option<Value> =
            sqlx::query_scalar("SELECT acloud_plugin_host.resource_state($1, $2, $3, $4)")
                .bind(&invocation.plugin)
                .bind(&invocation.tenant)
                .bind(kind)
                .bind(id)
                .fetch_one(connection)
                .await?;
        Ok(state.unwrap_or_default())
    }

    pub async fn write_on(
        &self,
        connection: &mut PgConnection,
        invocation: &Call,
        change: &Change,
    ) -> Result<()> {
        sqlx::query("SELECT acloud_plugin_host.write_rights($1, $2, $3)")
            .bind(&invocation.plugin)
            .bind(&invocation.tenant)
            .bind(Json(change))
            .execute(connection)
            .await?;
        Ok(())
    }

    pub async fn keep(&self, invocation: &Call, change: &Change) -> Result<String> {
        let token = sqlx::query_scalar(
            "INSERT INTO plugin_rights_pending (tenant, plugin_id, change)
             VALUES ($1, $2, $3) RETURNING token",
        )
        .bind(&invocation.tenant)
        .bind(&invocation.plugin)
        .bind(Json(change))
        .fetch_one(&self.db)
        .await?;
        Ok(token)
    }
}

pub async fn sweep_kept(connection: &mut PgConnection) -> acloud_base::Result<u64> {
    let swept =
        sqlx::query("DELETE FROM plugin_rights_pending WHERE expires_at <= clock_timestamp()")
            .execute(connection)
            .await?;
    Ok(swept.rows_affected())
}
