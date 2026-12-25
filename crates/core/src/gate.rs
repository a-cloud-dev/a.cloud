use acloud_base::{Actor, Gate, Lens};
use async_trait::async_trait;
use sqlx::PgConnection;

use crate::Result;
use crate::iam::{Iam, Resource};

#[async_trait]
impl Gate for Iam {
    async fn allows(&self, _: &mut PgConnection, actor: Actor, action: &str) -> Result<bool> {
        match actor {
            Actor::Person(id) => Ok(self.decide(id, action, Resource::SYSTEM).await?.allowed),
            Actor::Link(_) => Ok(false),
        }
    }

    async fn lenses(&self, _: &mut PgConnection, actors: &[Actor]) -> Result<Vec<Lens>> {
        let people: Vec<i64> = actors.iter().filter_map(|actor| person(*actor)).collect();
        let lenses = self.file_lenses(&people).await?;
        Ok(actors
            .iter()
            .map(|actor| {
                let lens = person(*actor).and_then(|id| lenses.get(&id));
                Lens::new(|held| lens.map_or(held, |lens| lens.effective(held)))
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
