mod audit;
pub mod catalogue;
mod choices;
mod evaluate;
mod explain;
mod gate;
mod held;
mod lens;
mod manage;
mod model;
mod naming;
mod store;
mod targets;

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use sqlx::PgConnection;

use acloud_base::refusals::Refusals;
use acloud_base::rights::{Kept, Proof};
use acloud_base::{Actor, Db, Error, Result};
use audit::refusal;

pub use choices::Choices;
use evaluate::Subject;
pub use evaluate::{
    Decision, Source, Step, Target, Verdict, applies_to, apply_rules, matches_subject, step,
};
pub use explain::{Explanation, Holding, Person, WhatCan, WhoCan};
pub use held::{Held, held_site};
pub use lens::FileLens;
pub use lens::Lenses;
pub use model::{Condition, Effect, Kind, Ladder, Principal, Resource, Rule, RuleFields};
pub use naming::{action_id, names_plugins, parse_action};
pub use store::read_rules;
pub use targets::RuleTargets;

#[derive(Clone)]
pub struct Iam {
    db: Db,
    refusals: Refusals,
    rules: Kept<Vec<Rule>>,
    counters: Arc<Counters>,
    targets: Arc<dyn RuleTargets>,
}

#[derive(Default)]
pub struct Counters {
    checks: AtomicU64,
    lookups: AtomicU64,
}

impl Counters {
    pub fn check(&self) {
        self.checks.fetch_add(1, Ordering::Relaxed);
    }

    pub fn lookup(&self) {
        self.lookups.fetch_add(1, Ordering::Relaxed);
    }
}

impl Iam {
    #[must_use]
    pub fn new(db: Db, proof: Proof, targets: Arc<dyn RuleTargets>) -> Self {
        Self {
            refusals: Refusals::new(db.clone()),
            db,
            rules: Kept::under(proof),
            counters: Arc::default(),
            targets,
        }
    }

    pub async fn drain_refusals(&self) {
        self.refusals.drain().await;
    }

    pub fn counters(&self) -> &Counters {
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

    async fn rules_snapshot_on(&self, c: &mut PgConnection) -> Result<Arc<Vec<Rule>>> {
        if let Some(rules) = self.rules.current() {
            return Ok(rules);
        }
        let asked = self.rules.moment();
        self.counters.lookup();
        let (revision, rules) = store::read_rules(c).await?;
        let rules = Arc::new(rules);
        self.rules.keep(asked.at(revision), &rules);
        Ok(rules)
    }

    async fn rules_snapshot(&self) -> Result<Arc<Vec<Rule>>> {
        if let Some(rules) = self.rules.current() {
            return Ok(rules);
        }
        self.rules_snapshot_on(&mut *self.db.connection().await?)
            .await
    }

    pub fn invalidate(&self) {
        self.rules.forget();
    }

    pub async fn decide(&self, user: i64, action: &str, resource: Resource) -> Result<Decision> {
        if resource.kind == Kind::Plugin {
            self.counters.check();
            let mut c = self.db.connection().await?;
            return self.targets.decide(&mut c, user, action, resource).await;
        }
        let held = self.held(user, resource).await?;
        self.authorize(user, action, resource, &held).await
    }

    pub async fn decide_held(
        &self,
        conn: &mut PgConnection,
        user: i64,
        actions: &[&str],
        resource: Resource,
        held: &Held,
    ) -> Result<Vec<Decision>> {
        let rules = self.rules_snapshot_on(conn).await?;
        let relevant: Vec<&Rule> = rules
            .iter()
            .filter(|rule| {
                actions
                    .iter()
                    .any(|action| evaluate::applies_to(rule, action, resource))
            })
            .collect();
        let groups = self.groups_on(conn, user, &relevant).await?;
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

    pub async fn require_held(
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
