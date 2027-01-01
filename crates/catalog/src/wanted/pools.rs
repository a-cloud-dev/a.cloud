use std::collections::{BTreeMap, BTreeSet};

use acloud_api::{
    PlannedAction, PlannedChange, PlannedMark, PlannedPart, PlannedPool, WantedState,
};
use acloud_apps::pools::{Pool, PoolChange};
use acloud_people::managers::Ability;

use super::{Now, PlanError, Planned, not_allowed};

#[derive(Default)]
pub struct PlannedPools {
    pub shown: Vec<PlannedPool>,
    pub change: PoolChange,
    pub wanted: BTreeMap<String, u32>,
}

pub(super) struct Places<'a> {
    now: &'a Now,
    wanted: &'a WantedState,
}

fn servers_of(pool: &Pool) -> u32 {
    u32::try_from(pool.servers).unwrap_or_default()
}

fn moved(from: Option<&str>, to: Option<&str>) -> PlannedChange {
    let part = PlannedPart::Pool;
    match (from, to) {
        (None, Some(to)) => {
            let says = format!("works in the pool {to} and may use all of its servers");
            PlannedChange::new((PlannedMark::Add, part), to, says).widening(true)
        }
        (Some(from), Some(to)) => {
            let says = format!("works in the pool {to}, no longer in {from}");
            PlannedChange::new((PlannedMark::Change, part), to, says)
        }
        (from, None) => {
            let from = from.unwrap_or_default();
            let says = format!("works on the general servers, no longer in the pool {from}");
            PlannedChange::new((PlannedMark::Remove, part), from, says)
        }
    }
}

impl<'a> Places<'a> {
    pub(super) const fn new(now: &'a Now, wanted: &'a WantedState) -> Self {
        Self { now, wanted }
    }

    fn may(&self) -> bool {
        self.now.reach.may(Ability::WritePools)
    }

    fn known(&self, pool: &str) -> Option<&'a Pool> {
        self.now.pools.iter().find(|one| one.name == pool)
    }

    fn place_of(&self, app: &str) -> Option<&'a str> {
        let mut pools = self.now.pools.iter();
        let holds = |pool: &&Pool| pool.apps.iter().any(|one| one == app);
        pools.find(holds).map(|pool| pool.name.as_str())
    }

    fn left(&self) -> Vec<&'a Pool> {
        let reach = &self.now.reach;
        let pools = self.now.pools.iter();
        let left = pools.filter(|pool| {
            pool.manager_id.as_ref() == Some(&reach.manager)
                && pool.set_name.as_ref() == Some(&reach.set)
                && !self.wanted.pools.contains_key(&pool.name)
        });
        left.collect()
    }

    pub(super) fn require_held(&self) -> Result<(), PlanError> {
        if self.may() {
            return Ok(());
        }
        let own = self.wanted.apps.iter();
        let own: BTreeMap<&str, Option<&str>> = own
            .map(|(id, _)| (id.as_str(), self.place_of(id)))
            .collect();
        let is_held = |name: &str, servers: u32| {
            let is_used = own.values().any(|place| *place == Some(name));
            is_used && self.known(name).map(servers_of) == Some(servers)
        };
        let pools = self.wanted.pools.iter();
        let pools = pools.filter(|(name, pool)| !is_held(name, pool.servers));
        let pools = pools.map(|(name, _)| name.as_str());
        let apps = self.wanted.apps.iter().filter_map(|(id, app)| {
            let pool = app.pool.as_deref()?;
            (own[id.as_str()] != Some(pool)).then_some(pool)
        });
        let other: BTreeSet<&str> = pools.chain(apps).collect();
        if other.is_empty() {
            return Ok(());
        }
        let other: Vec<&str> = other.into_iter().collect();
        Err(not_allowed(&format!(
            "This key may not make or change pools or put apps into them (it lacks pools:write), \
             and these do not stand as the file says: {}.",
            other.join(", ")
        )))
    }

    fn problems(&self) -> Vec<String> {
        let reach = &self.now.reach;
        let mut problems = Vec::new();
        for name in self.wanted.pools.keys() {
            let Some(pool) = self.known(name) else {
                continue;
            };
            match (&pool.manager_id, &pool.set_name) {
                (None, _) => problems.push(format!(
                    "The pool {name} was not made by this file. Take it in first with adopt."
                )),
                (Some(manager), _) if *manager != reach.manager => {
                    problems.push(format!("The pool {name} is managed by {manager}."));
                }
                (_, Some(set)) if *set != reach.set => {
                    problems.push(format!("The pool {name} belongs to the set {set}."));
                }
                _ => {}
            }
        }
        let gone: BTreeSet<&str> = match self.wanted.remove {
            true => self.left().iter().map(|pool| pool.name.as_str()).collect(),
            false => BTreeSet::new(),
        };
        for (id, app) in &self.wanted.apps {
            let Some(pool) = app.pool.as_deref() else {
                continue;
            };
            let is_there = self.known(pool).is_some() && !gone.contains(pool);
            if !is_there && !self.wanted.pools.contains_key(pool) {
                problems.push(format!(
                    "There is no pool {pool} for {id}. Write [pools.{pool}] with servers = 1 into \
                     the file."
                ));
            }
        }
        problems
    }

    fn shown(&self) -> Vec<PlannedPool> {
        let wanted = self.wanted.pools.iter().map(|(name, pool)| {
            let from = self.known(name).map(servers_of);
            let mark = match from {
                None => Some(PlannedMark::Add),
                Some(from) if from != pool.servers => Some(PlannedMark::Change),
                Some(_) => None,
            };
            PlannedPool {
                pool: name.clone(),
                mark,
                from,
                to: Some(pool.servers),
                running: 0,
            }
        });
        wanted.collect()
    }

    fn strangers(&self, pool: &Pool, planned: &Planned) -> Option<String> {
        let strangers = pool
            .apps
            .iter()
            .filter(|app| !self.wanted.apps.contains_key(*app) && !planned.removed.contains(app));
        let strangers: Vec<&str> = strangers.map(String::as_str).collect();
        if strangers.is_empty() {
            return None;
        }
        let is_seen = |app: &&str| self.now.reach.reaches(app);
        let which = if strangers.iter().all(is_seen) {
            format!(": {}", strangers.join(", "))
        } else {
            String::new()
        };
        Some(format!(
            "The pool {} cannot be removed: apps that this file does not manage work in it{which}. \
             Take them out first, or keep the pool.",
            pool.name
        ))
    }

    fn removal(&self, planned: &mut Planned) -> Vec<String> {
        let mut problems = Vec::new();
        for pool in self.left() {
            let name = &pool.name;
            if !self.wanted.remove {
                planned.notes.push(format!(
                    "The pool {name} is in the set but not in the file. It stays as it is. \
                     Apply with --remove to take it away."
                ));
                continue;
            }
            problems.extend(self.strangers(pool, planned));
            planned.pools.change.removed.push(name.clone());
            planned.pools.shown.push(PlannedPool {
                pool: name.clone(),
                mark: Some(PlannedMark::Remove),
                from: Some(servers_of(pool)),
                to: None,
                running: 0,
            });
        }
        problems
    }

    fn places(&self, planned: &mut Planned) {
        for (id, app) in &self.wanted.apps {
            let (from, to) = (self.place_of(id), app.pool.as_deref());
            let Some(plan) = planned.apps.iter_mut().find(|plan| plan.app == *id) else {
                continue;
            };
            if from == to {
                continue;
            }
            if !self.may() {
                plan.notes.push(format!(
                    "It works in the pool {}, which is not in the file. It stays there, as this \
                     key lacks pools:write.",
                    from.unwrap_or_default()
                ));
                continue;
            }
            if plan.action == PlannedAction::Nothing {
                plan.action = PlannedAction::Change;
            }
            plan.changes.push(moved(from, to));
            planned
                .pools
                .change
                .placed
                .push((id.clone(), to.map(str::to_owned)));
        }
    }

    pub(super) fn plan(&self, planned: &mut Planned) -> Result<(), PlanError> {
        if !self.may() {
            self.places(planned);
            return Ok(());
        }
        let problems = self.problems();
        if !problems.is_empty() {
            return Err(PlanError::Wrong(problems));
        }
        planned.pools.shown = self.shown();
        let wanted = self.wanted.pools.iter();
        planned.pools.change.set = wanted
            .map(|(id, pool)| (id.clone(), pool.servers))
            .collect();
        let problems = self.removal(planned);
        if !problems.is_empty() {
            return Err(PlanError::Wrong(problems));
        }
        self.places(planned);
        let stays = |pool: &&Pool| {
            !self.wanted.pools.contains_key(&pool.name)
                && !planned.pools.change.removed.contains(&pool.name)
        };
        let others = self.now.pools.iter().filter(stays);
        let others = others.map(|pool| (pool.name.clone(), servers_of(pool)));
        let own = self.wanted.pools.iter();
        let own = own.map(|(name, pool)| (name.clone(), pool.servers));
        planned.pools.wanted = others.chain(own).collect();
        Ok(())
    }
}
