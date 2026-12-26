mod audit;
pub mod catalogue;
mod choices;
mod evaluate;
mod explain;
mod held;
mod lens;
mod model;
pub(crate) mod plugin;
mod rules;
mod store;

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use sqlx::{PgConnection, PgExecutor, PgPool};

use crate::{Error, Result};
use acloud_base::rights::{Kept, Proof};

use acloud_base::refusals::Refusals;
use acloud_base::{Actor, Db};
pub(crate) use audit::refusal;
pub use choices::Choices;
use evaluate::Subject;
pub use evaluate::{Decision, Source, Step, Verdict};
pub use explain::{Explanation, Holding, Person, WhatCan, WhoCan};
pub use held::Held;
pub(crate) use held::held_site;
pub use lens::FileLens;
pub(crate) use lens::Lenses;
pub use model::{Condition, Effect, Kind, Ladder, Principal, Resource, Rule, RuleFields};
pub use plugin::PluginKind;

#[derive(Clone)]
pub struct Iam {
    pub(crate) db: PgPool,
    pub(crate) refusals: Refusals,
    rules: Kept<Vec<Rule>>,
    counters: Arc<Counters>,
}

#[derive(Default)]
pub(crate) struct Counters {
    checks: AtomicU64,
    lookups: AtomicU64,
}

impl Counters {
    pub(crate) fn check(&self) {
        self.checks.fetch_add(1, Ordering::Relaxed);
    }

    pub(crate) fn lookup(&self) {
        self.lookups.fetch_add(1, Ordering::Relaxed);
    }
}

impl Iam {
    pub(crate) fn new(db: PgPool, proof: Proof) -> Self {
        Self {
            refusals: Refusals::new(Db::new(db.clone())),
            db,
            rules: Kept::under(proof),
            counters: Arc::default(),
        }
    }

    pub async fn drain_refusals(&self) {
        self.refusals.drain().await;
    }

    pub(crate) fn counters(&self) -> &Counters {
        &self.counters
    }

    #[cfg(feature = "testing")]
    pub fn checks_made(&self) -> u64 {
        self.counters.checks.load(Ordering::Relaxed)
    }

    #[cfg(feature = "testing")]
    pub fn lookups_made(&self) -> u64 {
        self.counters.lookups.load(Ordering::Relaxed)
    }

    pub(crate) async fn rules_snapshot(&self, db: impl PgExecutor<'_>) -> Result<Arc<Vec<Rule>>> {
        if let Some(rules) = self.rules.current() {
            return Ok(rules);
        }
        let asked = self.rules.moment();
        self.counters.lookup();
        let (revision, rules) = store::read_rules(db).await?;
        let rules = Arc::new(rules);
        self.rules.keep(asked.at(revision), &rules);
        Ok(rules)
    }

    pub(crate) fn invalidate(&self) {
        self.rules.forget();
    }

    pub async fn decide(&self, user: i64, action: &str, resource: Resource) -> Result<Decision> {
        if resource.kind == Kind::Plugin {
            return self.decide_plugin(user, action, resource).await;
        }
        let held = self.held(user, resource).await?;
        self.authorize(user, action, resource, &held).await
    }

    pub(crate) async fn decide_held(
        &self,
        conn: &mut PgConnection,
        user: i64,
        actions: &[&str],
        resource: Resource,
        held: &Held,
    ) -> Result<Vec<Decision>> {
        let rules = self.rules_snapshot(&mut *conn).await?;
        let relevant: Vec<&Rule> = rules
            .iter()
            .filter(|rule| {
                actions
                    .iter()
                    .any(|action| evaluate::applies_to(rule, action, resource))
            })
            .collect();
        let groups = self.groups_for(conn, user, &relevant).await?;
        let subject = Subject {
            user,
            groups: &groups,
        };
        actions
            .iter()
            .map(|action| self.judge(&relevant, subject, action, resource, held))
            .collect()
    }

    pub async fn require(&self, user: i64, action: &str, resource: Resource) -> Result<()> {
        let held = self.held(user, resource).await?;
        self.require_held(user, action, resource, &held).await
    }

    pub(crate) async fn require_held(
        &self,
        user: i64,
        action: &str,
        resource: Resource,
        held: &Held,
    ) -> Result<()> {
        let decision = self.authorize(user, action, resource, held).await?;
        if decision.allowed {
            return Ok(());
        }
        if decision.hidden {
            return Err(Error::NotFound);
        }
        if let Some(refusal) = refusal(Actor::Person(user), action, resource, &decision) {
            self.refusals.note(refusal);
        }
        Err(Error::Forbidden)
    }
}
