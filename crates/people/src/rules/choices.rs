use super::Iam;
use super::explain::Person;
use super::model::Resource;
use crate::By;
use acloud_base::Result;

const LIMIT: i64 = 1000;

pub struct Choices {
    pub resources: Vec<(Resource, String)>,
    pub people: Vec<Person>,
}

impl Iam {
    pub async fn choices(&self, by: &By<'_>) -> Result<Choices> {
        self.manager(by).await?;
        let people = sqlx::query_as(
            "SELECT id, username, display_name FROM users
             WHERE NOT is_team AND deleted_at IS NULL ORDER BY lower(display_name), id LIMIT $1",
        )
        .bind(LIMIT)
        .fetch_all(&mut *self.db.connection().await?)
        .await?;
        let mut resources = vec![(Resource::SYSTEM, "The whole cloud".to_owned())];
        let mut c = self.db.connection().await?;
        resources.extend(self.targets.choices(&mut c).await?);
        Ok(Choices { resources, people })
    }
}
