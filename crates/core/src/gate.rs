use std::collections::{BTreeSet, HashMap};

use acloud_base::{ADMINISTER, Actor, Gate, Lens};
use acloud_files::Permissions;
use async_trait::async_trait;
use sqlx::PgConnection;

use crate::Result;
use crate::agents::WRITE;
use crate::iam::{Iam, Resource, held_site};
use crate::secret::unix_now;

const SCOPES: &str = "SELECT t.id, t.scopes
    FROM unnest($1::bigint[], $2::bigint[]) AS asked(token, person)
    JOIN agent_tokens t ON t.id = asked.token AND t.user_id = asked.person
    JOIN users u ON u.id = t.user_id
    WHERE t.revoked_at IS NULL AND t.expires_at > $3
      AND NOT u.is_disabled AND u.deleted_at IS NULL";

#[async_trait]
impl Gate for Iam {
    async fn allows(&self, c: &mut PgConnection, actor: Actor, action: &str) -> Result<bool> {
        match actor {
            Actor::Person(id) if action == ADMINISTER => administers(c, id).await,
            Actor::Person(id) => self.decides(c, id, action).await,
            Actor::Agent { person, token } => {
                let in_scope = match token {
                    Some(token) => scopes_of(c, &[(person, token)])
                        .await?
                        .get(&token)
                        .is_some_and(|scopes| scopes & WRITE != 0),
                    None => true,
                };
                if action == ADMINISTER || !in_scope {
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
        let scopes = scopes_of(c, &tokens).await?;
        let lenses = self.file_lenses(c, &people).await?;
        Ok(actors
            .iter()
            .map(|actor| {
                let lens = actor.account().map(|id| lenses.of(id));
                let kept = token_held(*actor).map_or(!0, |(_, token)| in_reach(scopes.get(&token)));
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

fn in_reach(scopes: Option<&i32>) -> i32 {
    match scopes {
        Some(scopes) if scopes & WRITE != 0 => !0,
        Some(_) => Permissions::READ.bits(),
        None => 0,
    }
}

async fn scopes_of(c: &mut PgConnection, tokens: &[(i64, i64)]) -> Result<HashMap<i64, i32>> {
    if tokens.is_empty() {
        return Ok(HashMap::new());
    }
    let rows: Vec<(i64, i32)> = sqlx::query_as(SCOPES)
        .bind(tokens.iter().map(|(_, token)| *token).collect::<Vec<_>>())
        .bind(tokens.iter().map(|(person, _)| *person).collect::<Vec<_>>())
        .bind(unix_now())
        .fetch_all(c)
        .await?;
    Ok(rows.into_iter().collect())
}

async fn administers(c: &mut PgConnection, id: i64) -> Result<bool> {
    Ok(sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM users WHERE id = $1 AND is_admin AND NOT is_disabled)",
    )
    .bind(id)
    .fetch_one(c)
    .await?)
}
