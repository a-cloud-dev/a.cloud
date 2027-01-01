use std::collections::HashMap;

use acloud_people::rules::{Decision, Effect, Holding, Kind, Ladder, Resource, RuleTargets};
use acloud_rights::targets;
use async_trait::async_trait;
use sqlx::PgConnection;

use crate::{Error, Result};

const NODE_BITS: &str = "SELECT CASE WHEN owns($1, id, owner_id) THEN 31 ELSE share_bits($1, id, $2) END FROM nodes WHERE id = $3";

#[derive(Default, Clone, Copy)]
pub struct Targets;

#[async_trait]
impl RuleTargets for Targets {
    async fn check(
        &self,
        c: &mut PgConnection,
        actions: &[String],
        effect: Effect,
        scope: Option<Resource>,
    ) -> Result<Ladder> {
        targets::check(c, actions, effect, scope).await
    }

    async fn decide(
        &self,
        c: &mut PgConnection,
        user: i64,
        action: &str,
        resource: Resource,
    ) -> Result<Decision> {
        targets::decide(c, user, action, resource).await
    }

    async fn choices(&self, c: &mut PgConnection) -> Result<Vec<(Resource, String)>> {
        targets::choices(c).await
    }

    async fn resources_of(&self, c: &mut PgConnection, user: i64) -> Result<Vec<Resource>> {
        targets::resources_of(c, user).await
    }

    async fn holding(
        &self,
        c: &mut PgConnection,
        user: i64,
        resource: Resource,
    ) -> Result<Option<Holding>> {
        targets::holding(c, user, resource).await
    }

    async fn label(&self, c: &mut PgConnection, resource: Resource) -> Result<String> {
        if resource.kind == Kind::Plugin {
            return targets::label(c, resource.id).await;
        }
        sqlx::query_scalar("SELECT name FROM nodes WHERE id = $1")
            .bind(resource.id)
            .fetch_optional(c)
            .await?
            .ok_or(Error::NotFound)
    }

    async fn file_bits(&self, c: &mut PgConnection, user: i64, node: i64) -> Result<i32> {
        let bits: Option<i32> = sqlx::query_scalar(NODE_BITS)
            .bind(user)
            .bind(acloud_base::secret::unix_now())
            .bind(node)
            .fetch_optional(c)
            .await?;
        Ok(bits.unwrap_or(0))
    }

    async fn token_reach(
        &self,
        c: &mut PgConnection,
        tokens: &[(i64, i64)],
    ) -> Result<HashMap<i64, i32>> {
        crate::iam::token_reach::token_reach(c, tokens).await
    }
}
