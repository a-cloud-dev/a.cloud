use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, PoisonError, RwLock};

use sqlx::PgConnection;

use crate::Result;

pub const GENERAL: &str = "";
pub const SIGN_SECONDS: i64 = 30;
pub const HELP_AFTER_SECONDS: i64 = 60;
pub(crate) const COUNTED_SECONDS: i64 = 15;
pub const JOBS_OF_A_SERVER: usize = 16;
const JOBS_OF_AN_APP: usize = 4;
const LOGINS_OF_AN_APP: usize = 32;
const LOGINS_A_SERVER: usize = 4;
const LOGINS_IN_A_POOL: usize = 8;

const LIVING: &str = "SELECT pool, count(*) FROM cloud_servers
    WHERE abs(seen_at - extract(epoch FROM now())) < $1 GROUP BY pool";
const SIGNS: &str = "SELECT pool, work FROM pool_signs
    WHERE abs(seen_at - extract(epoch FROM now())) < $1";
const OPEN_PARTS: &str = "SELECT plugin_id FROM part_signs
    WHERE abs(seen_at - extract(epoch FROM now())) < $1";

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Work {
    Apps,
    Letters,
    Search,
    Storage,
}

impl Work {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Apps => "apps",
            Self::Letters => "letters",
            Self::Search => "search",
            Self::Storage => "storage",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Whole { apps: usize },
    Shared { servers: usize },
    Helps,
    Leaves,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Seen {
    pub servers: BTreeMap<String, usize>,
    pub signs: BTreeSet<(String, String)>,
    pub pools: BTreeMap<String, BTreeSet<String>>,
    pub open_parts: BTreeSet<String>,
}

impl Seen {
    pub(super) async fn now(c: &mut PgConnection) -> Result<Self> {
        let living: Vec<(String, i64)> = sqlx::query_as(LIVING)
            .bind(COUNTED_SECONDS)
            .fetch_all(&mut *c)
            .await?;
        let signs: Vec<(String, String)> = sqlx::query_as(SIGNS)
            .bind(SIGN_SECONDS)
            .fetch_all(&mut *c)
            .await?;
        let open_parts: Vec<String> = sqlx::query_scalar(OPEN_PARTS)
            .bind(SIGN_SECONDS)
            .fetch_all(&mut *c)
            .await?;
        let pools = acloud_apps::pools::pools(c).await?;
        Ok(Self {
            servers: living
                .into_iter()
                .map(|(pool, count)| (pool, usize::try_from(count).unwrap_or(0)))
                .collect(),
            signs: signs.into_iter().collect(),
            pools: pools
                .into_iter()
                .map(|pool| (pool.name, pool.apps.into_iter().collect()))
                .collect(),
            open_parts: open_parts.into_iter().collect(),
        })
    }

    pub fn living(&self) -> usize {
        self.servers.values().sum::<usize>().max(1)
    }

    pub fn running(&self, pool: &str) -> usize {
        self.servers.get(pool).copied().unwrap_or(0)
    }

    fn of(&self, pool: &str) -> usize {
        self.running(pool).max(1)
    }

    fn does(&self, pool: &str, work: Work) -> bool {
        let sign = (pool.to_owned(), work.as_str().to_owned());
        self.signs.contains(&sign)
    }

    fn works_in(&self, app: &str) -> Option<&str> {
        let mut pools = self.pools.iter();
        let (pool, _) = pools.find(|(_, apps)| apps.contains(app))?;
        self.does(pool, Work::Apps).then_some(pool.as_str())
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Duty {
    pub pool: String,
    pub seen: Seen,
}

impl Duty {
    fn is_general(&self) -> bool {
        self.pool == GENERAL
    }

    pub fn is_unknown(&self) -> bool {
        !self.is_general() && !self.seen.pools.contains_key(&self.pool)
    }

    pub fn is_empty_pool(&self) -> bool {
        self.own_apps().is_some_and(BTreeSet::is_empty)
    }

    pub fn own_apps(&self) -> Option<&BTreeSet<String>> {
        self.seen.pools.get(&self.pool)
    }

    pub fn does(&self, work: Work) -> bool {
        self.is_general() || !self.seen.does(GENERAL, work)
    }

    pub fn of_other_apps(&self) -> Part {
        if self.is_general() {
            let servers = self.seen.of(GENERAL);
            return Part::Shared { servers };
        }
        if self.does(Work::Apps) {
            let servers = self.seen.living();
            return Part::Shared { servers };
        }
        Part::Leaves
    }

    pub fn of(&self, app: &str) -> Part {
        if let Some(own) = self.own_apps().filter(|apps| apps.contains(app)) {
            return Part::Whole { apps: own.len() };
        }
        match self.seen.works_in(app) {
            Some(_) if self.is_general() => Part::Helps,
            Some(_) => Part::Leaves,
            None => self.of_other_apps(),
        }
    }

    pub fn holds_ports_of(&self, app: &str) -> bool {
        match self.of(app) {
            Part::Whole { .. } | Part::Shared { .. } => true,
            Part::Helps | Part::Leaves => {
                self.does(Work::Apps) && !self.seen.open_parts.contains(app)
            }
        }
    }

    pub fn holders_of_ports(&self, app: &str) -> usize {
        match self.of(app) {
            Part::Whole { .. } => self.seen.of(&self.pool),
            Part::Shared { servers } => servers,
            Part::Helps | Part::Leaves => self.seen.living(),
        }
    }

    pub fn placed(&self) -> impl Iterator<Item = (&str, Part)> {
        let apps = self.seen.pools.values().flatten();
        apps.map(|app| (app.as_str(), self.of(app)))
    }

    pub fn logins(&self, app: &str) -> usize {
        if !matches!(self.of(app), Part::Whole { .. }) {
            return LOGINS_A_SERVER;
        }
        let workers = self.seen.of(&self.pool);
        let others = self.seen.living().saturating_sub(workers);
        let left = LOGINS_OF_AN_APP.saturating_sub(others * LOGINS_A_SERVER);
        (left / workers).clamp(LOGINS_A_SERVER, LOGINS_IN_A_POOL)
    }
}

impl Part {
    pub fn jobs(self) -> usize {
        match self {
            Self::Whole { apps } => JOBS_OF_A_SERVER.div_ceil(apps.max(1)).max(JOBS_OF_AN_APP),
            Self::Shared { servers } => JOBS_OF_AN_APP.div_ceil(servers.max(1)).max(1),
            Self::Helps => 1,
            Self::Leaves => 0,
        }
    }
}

#[derive(Debug, Default)]
pub(super) struct Duties(RwLock<Arc<Duty>>);

impl Duties {
    pub(super) fn now(&self) -> Arc<Duty> {
        Arc::clone(&self.0.read().unwrap_or_else(PoisonError::into_inner))
    }

    pub(super) fn set(&self, duty: Duty) {
        let mut held = self.0.write().unwrap_or_else(PoisonError::into_inner);
        if **held != duty {
            *held = Arc::new(duty);
        }
    }
}
