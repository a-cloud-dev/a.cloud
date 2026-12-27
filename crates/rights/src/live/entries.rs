use std::collections::HashMap;

use acloud_base::Result;
use sqlx::PgConnection;

use super::decide::{Actor, Answer, Question, Verdict, Who};
use super::snapshot::{People, Snapshot};
use crate::zones::ZoneSnapshot;

pub struct Entries {
    active: HashMap<String, i64>,
    snapshot: Snapshot,
}

impl Entries {
    pub async fn load(state: &mut PgConnection, people: Vec<i64>) -> Result<Self> {
        let active: Vec<(String, i64)> = sqlx::query_as(
            "SELECT scope, active_generation FROM plugin_component_scopes
             WHERE active_generation IS NOT NULL",
        )
        .fetch_all(&mut *state)
        .await?;
        Ok(Self {
            active: active.into_iter().collect(),
            snapshot: Snapshot::read(state, People::Of(people)).await?,
        })
    }

    pub fn zones(&self) -> &ZoneSnapshot {
        &self.snapshot.zones
    }

    pub fn enter(&self, scope: &str, zone: &str, (user, plugin): (i64, &str)) -> Option<&str> {
        let generation = *self.active.get(scope)?;
        let members = &self.snapshot.scopes.get(scope)?.get(&generation)?.members;
        let digest = &members.get(plugin)?.digest;
        let actor = Actor {
            scope,
            generation,
            who: Who::Person(Some(user)),
            zone,
        };
        let answer = self
            .snapshot
            .answer(&actor, Question::Enter { plugin, digest });
        matches!(answer, Answer::Decided(Verdict::Allowed(_))).then_some(digest.as_str())
    }
}
