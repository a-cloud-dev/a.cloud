use std::collections::BTreeSet;

use acloud_base::{ADMINISTER, Actor, Gate, Lens};
use async_trait::async_trait;
use sqlx::PgConnection;

use crate::Result;
use crate::iam::{Iam, Resource, held_site};

#[async_trait]
impl Gate for Iam {
    async fn allows(&self, c: &mut PgConnection, actor: Actor, action: &str) -> Result<bool> {
        match actor {
            Actor::Person(id) if action == ADMINISTER => administers(c, id).await,
            Actor::Agent(_) if action == ADMINISTER => Ok(false),
            Actor::Person(id) | Actor::Agent(id) => self.decides(c, id, action).await,
            Actor::Link(_) => Ok(false),
        }
    }

    async fn lenses(&self, c: &mut PgConnection, actors: &[Actor]) -> Result<Vec<Lens>> {
        let people: BTreeSet<i64> = actors.iter().filter_map(|actor| actor.account()).collect();
        let lenses = self.file_lenses(c, &people).await?;
        Ok(actors
            .iter()
            .map(|actor| {
                let lens = actor.account().map(|id| lenses.of(id));
                Lens::new(|held| lens.map_or(held, |lens| lens.effective(held)))
            })
            .collect())
    }
}

impl Iam {
    async fn decides(&self, c: &mut PgConnection, id: i64, action: &str) -> Result<bool> {
        let held = held_site(&mut *c, id).await?;
        let decisions = self
            .decide_held(c, id, &[action], Resource::SYSTEM, &held)
            .await?;
        Ok(decisions.iter().all(|decision| decision.allowed))
    }
}

async fn administers(c: &mut PgConnection, id: i64) -> Result<bool> {
    Ok(sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM users WHERE id = $1 AND is_admin AND NOT is_disabled)",
    )
    .bind(id)
    .fetch_one(c)
    .await?)
}
