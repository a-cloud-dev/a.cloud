use std::collections::BTreeSet;
use std::fmt;
use std::str::FromStr;

use acloud_base::secret::unix_now;
use acloud_base::{Error, Result};
use sqlx::PgConnection;

mod keys;

pub use keys::{
    KeyView, ManagerView, NewKey, Opened, end_key, end_keys_of_a_backup, make_key, managers,
    open_key, require_maker,
};

pub const KEY_PREFIX: &str = "acmanage_";
pub const LONGEST_DAYS: i64 = 365;

const STANDING: &str = "SELECT manager_id, abilities, apps, takes_over FROM app_manager_keys
    WHERE id = $1 AND made_by = $2 AND ended_at IS NULL AND expires_at > $3 FOR SHARE";

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Ability {
    ReadApps,
    WriteApps,
    ApproveApps,
    WriteSources,
    WritePools,
}

impl Ability {
    pub const ALL: [Self; 5] = [
        Self::ReadApps,
        Self::WriteApps,
        Self::ApproveApps,
        Self::WriteSources,
        Self::WritePools,
    ];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::ReadApps => "apps:read",
            Self::WriteApps => "apps:write",
            Self::ApproveApps => "apps:approve",
            Self::WriteSources => "sources:write",
            Self::WritePools => "pools:write",
        }
    }
}

impl fmt::Display for Ability {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

impl FromStr for Ability {
    type Err = Error;

    fn from_str(text: &str) -> Result<Self> {
        let mut known = Self::ALL.into_iter();
        known
            .find(|ability| ability.as_str() == text)
            .ok_or_else(|| Error::invalid("abilities", format!("{text} is unknown")))
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ManagerKey {
    pub id: i64,
    pub name: String,
    pub manager: String,
    pub set: String,
    pub maker: i64,
}

impl ManagerKey {
    pub(crate) fn named(&self) -> String {
        format!("{} (key {} {})", self.manager, self.id, self.name)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reach {
    pub manager: String,
    pub set: String,
    abilities: BTreeSet<Ability>,
    apps: Option<BTreeSet<String>>,
    takes_over: bool,
}

impl Reach {
    pub fn may(&self, ability: Ability) -> bool {
        self.abilities.contains(&ability)
    }

    pub const fn takes_over(&self) -> bool {
        self.takes_over
    }

    pub const fn is_limited(&self) -> bool {
        self.apps.is_some()
    }

    pub fn reaches(&self, app: &str) -> bool {
        self.apps.as_ref().is_none_or(|apps| apps.contains(app))
    }
}

#[derive(sqlx::FromRow)]
struct Standing {
    manager_id: String,
    abilities: Vec<String>,
    apps: Option<Vec<String>>,
    takes_over: bool,
}

pub(crate) async fn standing(c: &mut PgConnection, key: &ManagerKey) -> Result<Reach> {
    let found: Option<Standing> = sqlx::query_as(STANDING)
        .bind(key.id)
        .bind(key.maker)
        .bind(unix_now())
        .fetch_optional(c)
        .await?;
    let found = found
        .filter(|found| found.manager_id == key.manager)
        .ok_or(Error::Forbidden)?;
    Ok(Reach {
        abilities: abilities(&found.abilities)?,
        apps: found.apps.map(|apps| apps.into_iter().collect()),
        takes_over: found.takes_over,
        manager: found.manager_id,
        set: key.set.clone(),
    })
}

fn abilities(stored: &[String]) -> Result<BTreeSet<Ability>> {
    stored.iter().map(|ability| ability.parse()).collect()
}

pub fn is_short_name(name: &str) -> bool {
    let is_allowed = |byte: u8| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-';
    (1..=48).contains(&name.len())
        && name.bytes().all(is_allowed)
        && !name.starts_with('-')
        && !name.ends_with('-')
}
