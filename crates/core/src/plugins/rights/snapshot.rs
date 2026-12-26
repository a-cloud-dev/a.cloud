use std::collections::HashMap;

use sqlx::{FromRow, PgConnection, PgPool};

use acloud_rights::zones::{ZoneSnapshot, load_zones};
use crate::error::Result;
use acloud_base::transactions::begin_snapshot;

use super::super::components::ComponentHop;

const EDGES: &str = include_str!("../../../sql/plugins/rights/edges.sql");

pub(super) enum Accounts {
    All,
    Of(Vec<i64>),
}

#[derive(Clone, Copy, FromRow)]
pub(super) struct Account {
    pub(super) is_disabled: bool,
}

#[derive(Default)]
pub(super) struct Generation {
    pub(super) members: HashMap<String, String>,
    pub(super) edges: HashMap<String, HashMap<String, ComponentHop>>,
}

pub(super) struct Snapshot {
    pub(super) revision: i64,
    pub(super) scopes: HashMap<String, HashMap<i64, Generation>>,
    pub(super) zones: ZoneSnapshot,
    pub(super) accounts: HashMap<i64, Account>,
}

#[derive(FromRow)]
struct EdgeRow {
    scope: String,
    generation: i64,
    consumer: String,
    interface_id: String,
    #[sqlx(flatten)]
    hop: ComponentHop,
}

#[derive(FromRow)]
struct AccountRow {
    id: i64,
    #[sqlx(flatten)]
    account: Account,
}

impl Snapshot {
    pub(super) async fn load(db: &PgPool, accounts: Accounts) -> Result<Self> {
        let mut tx = begin_snapshot(db).await?;
        let snapshot = Self::read(&mut tx, accounts).await?;
        tx.commit().await?;
        Ok(snapshot)
    }

    pub(super) async fn read(tx: &mut PgConnection, accounts: Accounts) -> Result<Self> {
        let revision = sqlx::query_scalar("SELECT revision FROM plugin_rights_revision")
            .fetch_one(&mut *tx)
            .await?;
        let scopes = load_scopes(tx).await?;
        let zones = load_zones(tx).await?;
        let accounts = load_accounts(tx, accounts).await?;
        Ok(Self {
            revision,
            scopes,
            zones,
            accounts,
        })
    }
}

async fn load_scopes(tx: &mut PgConnection) -> Result<HashMap<String, HashMap<i64, Generation>>> {
    let mut scopes: HashMap<String, HashMap<i64, Generation>> = HashMap::new();
    let generations: Vec<(String, i64)> =
        sqlx::query_as("SELECT scope, generation FROM plugin_component_generations")
            .fetch_all(&mut *tx)
            .await?;
    for (scope, generation) in generations {
        scopes
            .entry(scope)
            .or_default()
            .entry(generation)
            .or_default();
    }
    let members: Vec<(String, i64, String, String)> = sqlx::query_as(
        "SELECT scope, generation, plugin_id, digest FROM plugin_component_live_members",
    )
    .fetch_all(&mut *tx)
    .await?;
    for (scope, generation, plugin, digest) in members {
        let found = scopes
            .entry(scope)
            .or_default()
            .entry(generation)
            .or_default();
        found.members.insert(plugin, digest);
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

async fn load_accounts(tx: &mut PgConnection, wanted: Accounts) -> Result<HashMap<i64, Account>> {
    let (all, some) = match wanted {
        Accounts::All => (true, Vec::new()),
        Accounts::Of(people) => (false, people),
    };
    let rows: Vec<AccountRow> =
        sqlx::query_as("SELECT id, is_disabled FROM users WHERE $1 OR id = ANY($2)")
            .bind(all)
            .bind(some)
            .fetch_all(tx)
            .await?;
    Ok(rows.into_iter().map(|row| (row.id, row.account)).collect())
}
