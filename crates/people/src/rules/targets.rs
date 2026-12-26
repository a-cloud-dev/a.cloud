use std::collections::HashMap;

use async_trait::async_trait;
use sqlx::PgConnection;

use super::evaluate::Decision;
use super::explain::Holding;
use super::model::{Effect, Ladder, Resource};
use acloud_base::Result;

#[async_trait]
pub trait RuleTargets: Send + Sync {
    async fn check(
        &self,
        c: &mut PgConnection,
        actions: &[String],
        effect: Effect,
        scope: Option<Resource>,
    ) -> Result<Ladder>;

    async fn decide(
        &self,
        c: &mut PgConnection,
        user: i64,
        action: &str,
        resource: Resource,
    ) -> Result<Decision>;

    async fn choices(&self, c: &mut PgConnection) -> Result<Vec<(Resource, String)>>;

    async fn resources_of(&self, c: &mut PgConnection, user: i64) -> Result<Vec<Resource>>;

    async fn holding(
        &self,
        c: &mut PgConnection,
        user: i64,
        resource: Resource,
    ) -> Result<Option<Holding>>;

    async fn label(&self, c: &mut PgConnection, resource: Resource) -> Result<String>;

    async fn file_bits(&self, c: &mut PgConnection, user: i64, node: i64) -> Result<i32>;

    async fn token_reach(
        &self,
        c: &mut PgConnection,
        tokens: &[(i64, i64)],
    ) -> Result<HashMap<i64, i32>>;
}
