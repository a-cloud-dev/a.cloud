use std::collections::{BTreeSet, HashMap};

use acloud_base::refusals::Refusal;
use acloud_base::{ADMINISTER, ADMINISTRATION, Actor, Error, Gate, Lens, Result, Verdict};
use async_trait::async_trait;
use sqlx::PgConnection;

use super::audit::refusal;
use super::{Iam, Resource, held_site};

const EVERYTHING: i32 = !0;

#[async_trait]
impl Gate for Iam {
    async fn allows(&self, c: &mut PgConnection, actor: Actor, action: &str) -> Result<Verdict> {
        match actor {
            Actor::Person(id) if action == ADMINISTER => {
                if administers(c, id).await? {
                    return Ok(Verdict::Allowed);
                }
                Ok(Verdict::Refused(Some(not_an_administrator(actor, action))))
            }
            Actor::Person(_) => self.decides(c, actor, action).await,
            Actor::Agent { person, token } => {
                let in_scope = match token {
                    Some(token) => {
                        let reach = self.targets.token_reach(c, &[(person, token)]).await?;
                        reach.get(&token) == Some(&EVERYTHING)
                    }
                    None => true,
                };
                if ADMINISTRATION.contains(&action) {
                    return Ok(Verdict::Refused(Some(not_an_administrator(actor, action))));
                }
                if !in_scope {
                    return Ok(Verdict::Refused(None));
                }
                self.decides(c, actor, action).await
            }
            Actor::Link(_) if ADMINISTRATION.contains(&action) => {
                Ok(Verdict::Refused(Some(not_an_administrator(actor, action))))
            }
            Actor::Link(_) => Ok(Verdict::Refused(None)),
        }
    }

    fn refused(&self, refusal: Refusal) {
        self.refusals.note(refusal);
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
    async fn decides(&self, c: &mut PgConnection, actor: Actor, action: &str) -> Result<Verdict> {
        let id = actor.account().ok_or(Error::Forbidden)?;
        let held = held_site(&mut *c, id).await?;
        let decisions = self
            .decide_held(c, id, &[action], Resource::SYSTEM, &held)
            .await?;
        let refused = decisions.iter().find(|decision| !decision.allowed);
        Ok(refused.map_or(Verdict::Allowed, |decision| {
            let by_rule = refusal(actor, action, Resource::SYSTEM, decision);
            let is_administration = ADMINISTRATION.contains(&action);
            Verdict::Refused(
                by_rule.or_else(|| is_administration.then(|| not_an_administrator(actor, action))),
            )
        }))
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

fn not_an_administrator(actor: Actor, action: &str) -> Refusal {
    Refusal {
        actor,
        action: action.to_owned(),
        kind: Resource::SYSTEM.kind.as_str(),
        object: Resource::SYSTEM.id,
        rule: None,
        reason: "only administrators may do this".to_owned(),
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
