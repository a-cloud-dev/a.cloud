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

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use sqlx::{PgConnection, PgExecutor, PgPool};

use crate::identity::Audit;
use crate::{Error, Result};

pub use choices::Choices;
use evaluate::Subject;
pub use evaluate::{Decision, Source, Step, Verdict};
pub use explain::{Explanation, Holding, Person, WhatCan, WhoCan};
pub use held::Held;
pub use lens::FileLens;
pub use model::{Condition, Effect, Kind, Ladder, Principal, Resource, Rule, RuleFields};
pub use plugin::PluginKind;

const CACHE_TTL: Duration = Duration::from_secs(2);

struct Cache {
    loaded: Option<Instant>,
    generation: u64,
    rules: Arc<Vec<Rule>>,
}

#[derive(Clone)]
pub struct Iam {
    pub(crate) db: PgPool,
    audit: Audit,
    cache: Arc<Mutex<Cache>>,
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
    pub(crate) fn new(db: PgPool, audit: Audit) -> Self {
        Self {
            db,
            audit,
            cache: Arc::new(Mutex::new(Cache {
                loaded: None,
                generation: 0,
                rules: Arc::new(Vec::new()),
            })),
            counters: Arc::default(),
        }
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
        if let Some(rules) = self.fresh() {
            return Ok(rules);
        }
        self.counters.lookup();
        let generation = self.kept().generation;
        let rules = Arc::new(store::read_rules(db).await?);
        let mut cache = self.kept();
        if cache.generation == generation {
            cache.rules = Arc::clone(&rules);
            cache.loaded = Some(Instant::now());
        }
        drop(cache);
        Ok(rules)
    }

    fn kept(&self) -> MutexGuard<'_, Cache> {
        self.cache.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn fresh(&self) -> Option<Arc<Vec<Rule>>> {
        let cache = self.kept();
        cache
            .loaded
            .filter(|at| at.elapsed() < CACHE_TTL)
            .map(|_| Arc::clone(&cache.rules))
    }

    pub(crate) fn invalidate(&self) {
        let mut cache = self.kept();
        cache.loaded = None;
        cache.generation += 1;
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
        if decision.denying_rule().is_some() {
            self.record_denial(user, action, resource, &decision).await;
        }
        Err(Error::Forbidden)
    }
}
