use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::{Duration, Instant};

use sqlx::{FromRow, PgConnection, PgPool};

use acloud_base::Result;
use acloud_base::transactions::begin_snapshot;

use super::decide::Given;
use super::hop::Hop;
use crate::zones::{POLICIES, ZONES, ZoneSnapshot, load_zones};

const USED_AGAIN_FOR: Duration = Duration::from_secs(3);
const EDGES: &str = include_str!("../../sql/live/edges.sql");
const GENERATIONS: &str = "SELECT scope, generation FROM plugin_component_generations";
const MEMBERS: &str =
    "SELECT scope, generation, plugin_id, digest FROM plugin_component_live_members";
const ACCOUNTS: &str = "SELECT id, is_disabled FROM users";
const ACCOUNTS_OF: &str = "SELECT id, is_disabled FROM users WHERE id = ANY($1)";
const REVISION: &str = "SELECT revision FROM plugin_rights_revision";
const USES: &str = include_str!("../../sql/live/uses.sql");
pub const SNAPSHOT_READS: [&str; 7] =
    [GENERATIONS, MEMBERS, USES, EDGES, ZONES, POLICIES, ACCOUNTS];

pub(super) enum People {
    All,
    Of(Vec<i64>),
}

#[derive(Clone, Copy, FromRow)]
pub(super) struct Account {
    pub(super) is_disabled: bool,
}

pub(super) struct Accounts(pub(super) HashMap<i64, Account>);

pub(super) struct Member {
    pub(super) digest: String,
    uses: HashMap<String, HashSet<String>>,
}

impl Member {
    pub(super) fn holds(&self, given: Given<'_>) -> bool {
        self.uses
            .get(given.capability)
            .is_some_and(|resources| resources.contains(given.resource))
    }
}

#[derive(Default)]
pub(super) struct Generation {
    pub(super) members: HashMap<String, Member>,
    pub(super) edges: HashMap<String, HashMap<String, Hop>>,
}

pub(super) struct Snapshot {
    begun: Instant,
    pub(super) revision: i64,
    pub(super) scopes: HashMap<String, HashMap<i64, Generation>>,
    pub(super) zones: ZoneSnapshot,
    pub(super) accounts: Accounts,
}

#[derive(FromRow)]
struct EdgeRow {
    scope: String,
    generation: i64,
    consumer: String,
    interface_id: String,
    #[sqlx(flatten)]
    hop: Hop,
}

#[derive(FromRow)]
struct AccountRow {
    id: i64,
    #[sqlx(flatten)]
    account: Account,
}

impl Snapshot {
    pub(super) async fn newest(db: &PgPool, known: Option<Arc<Self>>) -> Result<Arc<Self>> {
        if let Some(known) = known.filter(|known| known.begun.elapsed() < USED_AGAIN_FOR) {
            let revision: i64 = sqlx::query_scalar(REVISION).fetch_one(db).await?;
            if known.revision == revision {
                return Ok(known);
            }
        }
        Self::load(db).await
    }

    pub(super) async fn load(db: &PgPool) -> Result<Arc<Self>> {
        let mut tx = begin_snapshot(db).await?;
        let snapshot = Self::read(&mut tx, People::All).await?;
        tx.commit().await?;
        Ok(Arc::new(snapshot))
    }

    pub(super) async fn read(tx: &mut PgConnection, people: People) -> Result<Self> {
        let begun = Instant::now();
        let revision = sqlx::query_scalar(REVISION).fetch_one(&mut *tx).await?;
        let scopes = load_scopes(tx).await?;
        let zones = load_zones(tx).await?;
        let accounts = Accounts::load(tx, people).await?;
        Ok(Self {
            begun,
            revision,
            scopes,
            zones,
            accounts,
        })
    }
}

async fn load_scopes(tx: &mut PgConnection) -> Result<HashMap<String, HashMap<i64, Generation>>> {
    let mut scopes: HashMap<String, HashMap<i64, Generation>> = HashMap::new();
    let generations: Vec<(String, i64)> = sqlx::query_as(GENERATIONS).fetch_all(&mut *tx).await?;
    for (scope, generation) in generations {
        scopes
            .entry(scope)
            .or_default()
            .entry(generation)
            .or_default();
    }
    let members: Vec<(String, i64, String, String)> =
        sqlx::query_as(MEMBERS).fetch_all(&mut *tx).await?;
    for (scope, generation, plugin, digest) in members {
        let found = scopes
            .entry(scope)
            .or_default()
            .entry(generation)
            .or_default();
        let member = Member {
            digest,
            uses: HashMap::new(),
        };
        found.members.insert(plugin, member);
    }
    let uses: Vec<(String, i64, String, String, String)> =
        sqlx::query_as(USES).fetch_all(&mut *tx).await?;
    for (scope, generation, plugin, capability, resource) in uses {
        let member = scopes
            .get_mut(&scope)
            .and_then(|found| found.get_mut(&generation))
            .and_then(|found| found.members.get_mut(&plugin));
        if let Some(member) = member {
            member.uses.entry(capability).or_default().insert(resource);
        }
    }
    let edges: Vec<EdgeRow> = sqlx::query_as(EDGES).fetch_all(&mut *tx).await?;
    for edge in edges {
        let found = scopes
            .entry(edge.scope)
            .or_default()
            .entry(edge.generation)
            .or_default();
        let bound = found.edges.entry(edge.consumer).or_default();
        bound.insert(edge.interface_id, edge.hop);
    }
    Ok(scopes)
}

impl Accounts {
    async fn load(tx: &mut PgConnection, wanted: People) -> Result<Self> {
        let asked = match wanted {
            People::All => sqlx::query_as(ACCOUNTS),
            People::Of(people) => sqlx::query_as(ACCOUNTS_OF).bind(people),
        };
        let rows: Vec<AccountRow> = asked.fetch_all(tx).await?;
        Ok(Self(
            rows.into_iter().map(|row| (row.id, row.account)).collect(),
        ))
    }
}
