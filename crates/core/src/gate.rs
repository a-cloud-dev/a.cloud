use std::collections::BTreeSet;

use acloud_base::{Actor, Gate, Lens};
use async_trait::async_trait;
use sqlx::PgConnection;

use crate::Result;
use crate::iam::{Iam, Lenses, Resource};

#[async_trait]
impl Gate for Iam {
    async fn allows(&self, _: &mut PgConnection, actor: Actor, action: &str) -> Result<bool> {
        match actor {
            Actor::Person(id) => Ok(self.decide(id, action, Resource::SYSTEM).await?.allowed),
            Actor::Link(_) => Ok(false),
        }
    }

    async fn lenses(&self, c: &mut PgConnection, actors: &[Actor]) -> Result<Vec<Lens>> {
        let people: BTreeSet<i64> = actors.iter().filter_map(|actor| person(*actor)).collect();
        let lenses = Lenses::load(c, &people).await?;
        Ok(actors
            .iter()
            .map(|actor| {
                let lens = person(*actor).map(|id| lenses.of(id));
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
