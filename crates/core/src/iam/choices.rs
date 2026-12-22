use super::Iam;
use super::catalogue::MANAGE;
use super::explain::Person;
use super::model::Resource;
use crate::Result;

const LIMIT: i64 = 1000;

pub struct Choices {
    pub resources: Vec<(Resource, String)>,
    pub people: Vec<Person>,
}

impl Iam {
    pub async fn choices(&self, actor: i64) -> Result<Choices> {
        self.require(actor, MANAGE, Resource::SYSTEM).await?;
        let people = sqlx::query_as(
            "SELECT id, username, display_name FROM users
             WHERE NOT is_team AND deleted_at IS NULL ORDER BY lower(display_name), id LIMIT $1",
        )
        .bind(LIMIT)
        .fetch_all(&self.db)
        .await?;
        let mut resources = vec![(Resource::SYSTEM, "The whole cloud".to_owned())];
        resources.extend(self.plugin_choices().await?);
        Ok(Choices { resources, people })
    }
}
