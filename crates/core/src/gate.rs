use acloud_base::{Actor, Gate, Lens};
use async_trait::async_trait;
use sqlx::PgConnection;

use crate::Result;
use crate::iam::{Iam, Resource, held_site};

#[async_trait]
impl Gate for Iam {
    async fn allows(&self, c: &mut PgConnection, actor: Actor, action: &str) -> Result<bool> {
        let Some(id) = person(actor) else {
            return Ok(false);
        };
        let held = held_site(&mut *c, id).await?;
        let decisions = self
            .decide_held(c, id, &[action], Resource::SYSTEM, &held)
            .await?;
        Ok(decisions.iter().all(|decision| decision.allowed))
    }

    async fn lenses(&self, c: &mut PgConnection, actors: &[Actor]) -> Result<Vec<Lens>> {
        let people = actors.iter().filter_map(|actor| person(*actor)).collect();
        let lenses = self.file_lenses(c, &people).await?;
        Ok(actors
            .iter()
            .map(|actor| match person(*actor) {
                Some(id) => Lens::new(|held| lenses.of(id).effective(held)),
                None => Lens::new(|held| held),
            })
            .collect())
    }
}

const fn person(actor: Actor) -> Option<i64> {
    match actor {
        Actor::Person(id) => Some(id),
        Actor::Link(_) => None,
    }
}
