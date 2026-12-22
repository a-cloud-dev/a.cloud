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
        let spaces: Vec<(i64, String)> =
            sqlx::query_as("SELECT id, name FROM wiki_spaces ORDER BY lower(name), id LIMIT $1")
                .bind(LIMIT)
                .fetch_all(&self.db)
                .await?;
        let projects: Vec<(i64, String)> =
            sqlx::query_as("SELECT id, name FROM projects ORDER BY lower(name), id LIMIT $1")
                .bind(LIMIT)
                .fetch_all(&self.db)
                .await?;
        let people = sqlx::query_as(
            "SELECT id, username, display_name FROM users
             WHERE NOT is_team AND deleted_at IS NULL ORDER BY lower(display_name), id LIMIT $1",
        )
        .bind(LIMIT)
        .fetch_all(&self.db)
        .await?;
        let mut resources = vec![(Resource::SYSTEM, "The whole cloud".to_owned())];
        resources.extend(
            spaces
                .into_iter()
                .map(|(id, name)| (Resource::space(id), name)),
        );
        resources.extend(
            projects
                .into_iter()
                .map(|(id, name)| (Resource::project(id), name)),
        );
        resources.extend(self.plugin_choices().await?);
        Ok(Choices { resources, people })
    }
}
