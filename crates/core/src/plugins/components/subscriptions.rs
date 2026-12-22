use serde_json::json;
use sqlx::PgConnection;

use super::super::Plugins;
use super::audit::record;
use super::check_scope;
use super::error::ComponentError;
use super::generations::{bump_revision, lock_scope};
use super::resolve::ArtifactRef;

const DECLARED: &str = include_str!("../../../sql/plugins/component_subscriptions.sql");

const APPROVE: &str = "INSERT INTO plugin_component_subscriptions
    (scope, consumer, consumer_digest, source, name)
    SELECT $1, a.plugin_id, a.digest, $4, $5 FROM plugin_component_artifacts a
    WHERE a.plugin_id = $2 AND a.digest = $3
      AND coalesce(a.manifest_json -> 'subscriptions', '[]')
          @> jsonb_build_array(jsonb_build_object('source', $4::text, 'name', $5::text))
    ON CONFLICT DO NOTHING";

const REVOKE: &str = "DELETE FROM plugin_component_subscriptions
    WHERE (scope, consumer, consumer_digest, source, name) = ($1, $2, $3, $4, $5)";

const DROP_WAITING: &str = "DELETE FROM plugin_work
    WHERE scope = $1 AND plugin_id = $2 AND kind = 'event' AND payload ->> 'source' = $3
      AND name = $4";

const IS_APPROVED: &str = "SELECT EXISTS (SELECT 1 FROM plugin_component_subscriptions
    WHERE (scope, consumer, consumer_digest, source, name) = ($1, $2, $3, $4, $5))";

#[derive(Clone, Debug, PartialEq, Eq, sqlx::FromRow)]
pub struct ComponentSubscription {
    pub consumer: String,
    pub consumer_digest: String,
    pub source: String,
    pub name: String,
    pub approved: bool,
    #[sqlx(default)]
    pub text: Option<String>,
    #[sqlx(default)]
    pub undeclared: bool,
}

pub(super) async fn declared_subscriptions(
    tx: &mut PgConnection,
    scope: &str,
    artifacts: &[ArtifactRef],
) -> crate::Result<Vec<ComponentSubscription>> {
    let (plugins, digests): (Vec<&str>, Vec<&str>) = artifacts
        .iter()
        .map(|one| (one.plugin.as_str(), one.digest.as_str()))
        .unzip();
    Ok(sqlx::query_as(DECLARED)
        .bind(scope)
        .bind(plugins)
        .bind(digests)
        .fetch_all(tx)
        .await?)
}

impl Plugins {
    pub async fn set_component_subscription(
        &self,
        scope: &str,
        subscription: &ComponentSubscription,
        actor: Option<i64>,
    ) -> Result<(), ComponentError> {
        check_scope(scope)?;
        let mut tx = self.db.begin().await?;
        lock_scope(&mut tx, scope).await?;
        if write(&mut tx, scope, subscription).await? {
            bump_revision(&mut tx, scope).await?;
            let action = if subscription.approved {
                "component.approve_subscription"
            } else {
                "component.revoke_subscription"
            };
            let details = json!({
                "scope": scope, "source": subscription.source, "name": subscription.name,
                "consumer_digest": subscription.consumer_digest,
            });
            record(&mut tx, actor, action, &subscription.consumer, details).await?;
        }
        tx.commit().await?;
        Ok(())
    }
}

async fn run(
    tx: &mut PgConnection,
    statement: &'static str,
    scope: &str,
    one: &ComponentSubscription,
) -> crate::Result<u64> {
    let done = sqlx::query(statement)
        .bind(scope)
        .bind(&one.consumer)
        .bind(&one.consumer_digest)
        .bind(&one.source)
        .bind(&one.name)
        .execute(tx)
        .await?;
    Ok(done.rows_affected())
}

async fn write(
    tx: &mut PgConnection,
    scope: &str,
    one: &ComponentSubscription,
) -> Result<bool, ComponentError> {
    if !one.approved {
        let removed = run(tx, REVOKE, scope, one).await? != 0;
        sqlx::query(DROP_WAITING)
            .bind(scope)
            .bind(&one.consumer)
            .bind(&one.source)
            .bind(&one.name)
            .execute(tx)
            .await?;
        return Ok(removed);
    }
    if run(tx, APPROVE, scope, one).await? != 0 {
        return Ok(true);
    }
    let exists: bool = sqlx::query_scalar(IS_APPROVED)
        .bind(scope)
        .bind(&one.consumer)
        .bind(&one.consumer_digest)
        .bind(&one.source)
        .bind(&one.name)
        .fetch_one(tx)
        .await?;
    if exists {
        Ok(false)
    } else {
        Err(ComponentError::NotDeclared)
    }
}
