use serde_json::{Value, json};
use sqlx::PgConnection;

use acloud_base::rights::commit_rights;

use super::super::Plugins;
use super::audit::record;
use super::check_scope;
use super::error::ComponentError;
use super::generations::{bump_revision, lock_scope};
use super::refusals::{ComponentRefusal, decide};
use super::resolve::ComponentEdge;

const EXISTS: &str = "SELECT EXISTS (SELECT 1 FROM plugin_component_approvals
    WHERE (scope, consumer, consumer_digest, interface_id, provider, provider_digest)
        = ($1, $2, $3, $4, $5, $6))";

const INSERT: &str = include_str!("../../../sql/plugins/insert_component_approval.sql");

const DELETE: &str = "DELETE FROM plugin_component_approvals
    WHERE (scope, consumer, consumer_digest, interface_id, provider, provider_digest)
        = ($1, $2, $3, $4, $5, $6)";

const REPLACED: &str = "DELETE FROM plugin_component_approvals
    WHERE (scope, consumer, consumer_digest, interface_id) = ($1, $2, $3, $4) AND provider <> $5
    RETURNING provider";

const PROVIDED: &str = "SELECT provided
    FROM plugin_component_artifacts a
    CROSS JOIN LATERAL jsonb_array_elements(a.manifest_json -> 'provides') AS provided
    WHERE (a.plugin_id, a.digest) = ($1, $2)
      AND provided ->> 'interface' = split_part($3, '@', 1)";

impl Plugins {
    pub async fn set_component_approval(
        &self,
        scope: &str,
        edge: &ComponentEdge,
        approved: bool,
        actor: Option<i64>,
    ) -> Result<(), ComponentError> {
        check_scope(scope)?;
        let mut tx = acloud_base::transactions::begin(&self.db).await?;
        lock_scope(&mut tx, scope).await?;
        sqlx::query("SELECT id FROM plugins WHERE id IN ($1, $2) ORDER BY id FOR SHARE")
            .bind(&edge.consumer)
            .bind(&edge.provider)
            .fetch_all(&mut *tx)
            .await?;
        let refusal = ComponentRefusal::connection(&edge.consumer, &edge.interface, &edge.provider);
        decide(&mut tx, scope, &refusal, approved).await?;
        let statement = if approved { INSERT } else { DELETE };
        let changed = run(&mut tx, statement, scope, edge).await? != 0;
        if !changed {
            if approved && !exists(&mut tx, scope, edge).await? {
                return Err(ComponentError::NotDeclared);
            }
            tx.commit().await?;
            return Ok(());
        }
        bump_revision(&mut tx, scope).await?;
        if approved {
            record_approval(&mut tx, scope, edge, actor).await?;
        } else {
            let details = details(&mut tx, scope, edge).await?;
            let action = "component.revoke_approval";
            record(&mut tx, actor, action, &edge.consumer, details).await?;
        }
        commit_rights(tx).await?;
        Ok(())
    }
}

async fn run(
    tx: &mut PgConnection,
    statement: &'static str,
    scope: &str,
    edge: &ComponentEdge,
) -> crate::Result<u64> {
    let done = sqlx::query(statement)
        .bind(scope)
        .bind(&edge.consumer)
        .bind(&edge.consumer_digest)
        .bind(&edge.interface)
        .bind(&edge.provider)
        .bind(&edge.provider_digest)
        .execute(tx)
        .await?;
    Ok(done.rows_affected())
}

async fn exists(tx: &mut PgConnection, scope: &str, edge: &ComponentEdge) -> crate::Result<bool> {
    Ok(sqlx::query_scalar(EXISTS)
        .bind(scope)
        .bind(&edge.consumer)
        .bind(&edge.consumer_digest)
        .bind(&edge.interface)
        .bind(&edge.provider)
        .bind(&edge.provider_digest)
        .fetch_one(tx)
        .await?)
}

pub(super) async fn approve_on(
    tx: &mut PgConnection,
    scope: &str,
    edge: &ComponentEdge,
    actor: Option<i64>,
) -> Result<(), ComponentError> {
    if run(tx, INSERT, scope, edge).await? == 0 {
        return if exists(tx, scope, edge).await? {
            Ok(())
        } else {
            Err(ComponentError::NotDeclared)
        };
    }
    record_approval(tx, scope, edge, actor).await
}

async fn record_approval(
    tx: &mut PgConnection,
    scope: &str,
    edge: &ComponentEdge,
    actor: Option<i64>,
) -> Result<(), ComponentError> {
    let replaced: Vec<String> = sqlx::query_scalar(REPLACED)
        .bind(scope)
        .bind(&edge.consumer)
        .bind(&edge.consumer_digest)
        .bind(&edge.interface)
        .bind(&edge.provider)
        .fetch_all(&mut *tx)
        .await?;
    let mut details = details(tx, scope, edge).await?;
    if !replaced.is_empty() {
        details["replaces"] = json!(replaced.join(", "));
    }
    record(tx, actor, "component.approve", &edge.consumer, details).await?;
    Ok(())
}

async fn details(tx: &mut PgConnection, scope: &str, edge: &ComponentEdge) -> crate::Result<Value> {
    let provided: Option<Value> = sqlx::query_scalar(PROVIDED)
        .bind(&edge.provider)
        .bind(&edge.provider_digest)
        .bind(&edge.interface)
        .fetch_optional(tx)
        .await?;
    let mut details = json!({
        "scope": scope,
        "interface": edge.interface,
        "consumer_digest": edge.consumer_digest,
        "provider": edge.provider,
        "provider_digest": edge.provider_digest,
    });
    if let Some(provided) = provided {
        details["reads"] = named(&provided["reads"]);
        details["changes"] = named(&provided["changes"]);
        details["personal"] = json!((provided["personal"] == true).to_string());
    }
    Ok(details)
}

fn named(functions: &Value) -> Value {
    let names: Vec<&str> = functions
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect();
    json!(names.join(", "))
}
