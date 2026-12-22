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
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use sqlx::PgPool;

use crate::identity::Audit;
use crate::{Error, Result};

pub use choices::Choices;
pub use evaluate::{Decision, Source, Step, Verdict};
pub use explain::{Explanation, Holding, Person, WhatCan, WhoCan};
pub use held::Held;
pub use lens::FileLens;
pub use model::{Condition, Effect, Kind, Ladder, Principal, Resource, Rule, RuleFields};
pub use plugin::PluginKind;

const CACHE_TTL: Duration = Duration::from_secs(2);

struct Cache {
    loaded: Option<Instant>,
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

    pub(crate) async fn rules_snapshot(&self) -> Result<Arc<Vec<Rule>>> {
        if let Some(rules) = self.fresh() {
            return Ok(rules);
        }
        self.counters.lookup();
        let rules = Arc::new(self.load_rules().await?);
        let mut cache = self.cache.lock().unwrap_or_else(PoisonError::into_inner);
        cache.rules = Arc::clone(&rules);
        cache.loaded = Some(Instant::now());
        Ok(rules)
    }

    fn fresh(&self) -> Option<Arc<Vec<Rule>>> {
        let cache = self.cache.lock().unwrap_or_else(PoisonError::into_inner);
        cache
            .loaded
            .filter(|at| at.elapsed() < CACHE_TTL)
            .map(|_| Arc::clone(&cache.rules))
    }

    pub(crate) fn invalidate(&self) {
        let mut cache = self.cache.lock().unwrap_or_else(PoisonError::into_inner);
        cache.loaded = None;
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
        user: i64,
        actions: &[&str],
        resource: Resource,
        held: &Held,
    ) -> Result<Vec<Decision>> {
        let mut decisions = Vec::with_capacity(actions.len());
        for action in actions {
            decisions.push(self.authorize(user, action, resource, held).await?);
        }
        Ok(decisions)
    }

    pub async fn decide_all(
        &self,
        user: i64,
        actions: &[&str],
        resource: Resource,
    ) -> Result<Vec<Decision>> {
        let held = self.held(user, resource).await?;
        let mut decisions = Vec::with_capacity(actions.len());
        for action in actions {
            decisions.push(self.authorize(user, action, resource, &held).await?);
        }
        Ok(decisions)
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
