use std::collections::{BTreeSet, HashMap};

use acloud_base::{ADMINISTER, ADMINISTRATION, Actor, Gate, Lens};
use async_trait::async_trait;
use sqlx::PgConnection;

use super::{Iam, Resource, held_site};
use acloud_base::Result;

const EVERYTHING: i32 = !0;

#[async_trait]
impl Gate for Iam {
    async fn allows(&self, c: &mut PgConnection, actor: Actor, action: &str) -> Result<bool> {
        match actor {
            Actor::Person(id) if action == ADMINISTER => administers(c, id).await,
            Actor::Person(id) => self.decides(c, id, action).await,
            Actor::Agent { person, token } => {
                let in_scope = match token {
                    Some(token) => {
                        let reach = self.targets.token_reach(c, &[(person, token)]).await?;
                        reach.get(&token) == Some(&EVERYTHING)
                    }
                    None => true,
                };
                if ADMINISTRATION.contains(&action) || !in_scope {
                    return Ok(false);
                }
                self.decides(c, person, action).await
            }
            Actor::Link(_) => Ok(false),
        }
    }

    async fn lenses(&self, c: &mut PgConnection, actors: &[Actor]) -> Result<Vec<Lens>> {
        let people: BTreeSet<i64> = actors.iter().filter_map(|actor| actor.account()).collect();
        let tokens: Vec<(i64, i64)> = actors
            .iter()
            .filter_map(|actor| token_held(*actor))
            .collect();
        let reach = if tokens.is_empty() {
            HashMap::new()
        } else {
            self.targets.token_reach(c, &tokens).await?
        };
        let lenses = self.file_lenses(c, &people).await?;
        Ok(actors
            .iter()
            .map(|actor| {
                let lens = actor.account().map(|id| lenses.of(id));
                let kept = token_held(*actor).map_or(EVERYTHING, |(_, token)| {
                    reach.get(&token).copied().unwrap_or(0)
                });
                Lens::new(|held| lens.map_or(held, |lens| lens.effective(held)) & kept)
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

const fn token_held(actor: Actor) -> Option<(i64, i64)> {
    match actor {
        Actor::Agent {
            person,
            token: Some(token),
        } => Some((person, token)),
        Actor::Agent { token: None, .. } | Actor::Person(_) | Actor::Link(_) => None,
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
