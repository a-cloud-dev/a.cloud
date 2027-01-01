use std::collections::HashMap;

use acloud_base::secret::unix_now;
use acloud_base::{Ctx, Error, Result, Tx, only};
use sqlx::PgConnection;

use crate::sql::query;
use crate::{Node, Permissions};

query!(LOAD, "write/load.sql");

const OWNERS: &str = "SELECT DISTINCT held_with(owner_id) FROM nodes WHERE id = ANY($1)";
const BUMP: &str = include_str!("../sql/write/bump.sql");

#[derive(sqlx::FromRow)]
struct Loaded {
    #[sqlx(flatten)]
    node: Node,
    held: i32,
    home: i64,
    is_reachable: bool,
    is_mount: bool,
}

#[derive(Clone)]
pub(crate) struct Held {
    pub node: Node,
    pub home: i64,
    pub is_reachable: bool,
    pub is_mount: bool,
    given: Permissions,
    left: Permissions,
}

impl Held {
    pub(crate) fn require(&self, needed: Permissions) -> Result<()> {
        if self.given.bits() == 0 {
            return Err(Error::NotFound);
        }
        self.left.require(needed)
    }

    pub(crate) fn require_giving(&self, wanted: Permissions) -> Result<()> {
        self.require(Permissions::READ)?;
        self.given.require(wanted)?;
        self.left.require(wanted)
    }

    pub(crate) fn require_live_folder(&self) -> Result<()> {
        if self.node.is_dir && self.is_reachable {
            Ok(())
        } else {
            Err(Error::ParentMissing)
        }
    }

    pub(crate) fn live_parent(&self) -> Result<i64> {
        self.node
            .parent_id
            .filter(|_| self.is_reachable)
            .ok_or(Error::NotFound)
    }
}

pub(crate) async fn owners(tx: &mut Tx, ids: &[i64]) -> Result<Vec<i64>> {
    tx.hold_found(OWNERS, ids).await
}

pub(crate) async fn hold(tx: &mut Tx, ctx: &Ctx<'_>, id: i64) -> Result<Held> {
    let owners = owners(tx, &[id]).await?;
    let [held] = load(tx.conn().await?, ctx, &owners, [id]).await?;
    Ok(held)
}

pub(crate) async fn look(c: &mut PgConnection, ctx: &Ctx<'_>, id: i64) -> Result<Held> {
    let owners: Vec<i64> = sqlx::query_scalar(OWNERS)
        .bind([id].as_slice())
        .fetch_all(&mut *c)
        .await?;
    let [held] = load(c, ctx, &owners, [id]).await?;
    Ok(held)
}

pub(crate) async fn load<const N: usize>(
    c: &mut PgConnection,
    ctx: &Ctx<'_>,
    owners: &[i64],
    ids: [i64; N],
) -> Result<[Held; N]> {
    let rows: Vec<Loaded> = sqlx::query_as(LOAD.as_str())
        .bind(ctx.require_person()?)
        .bind(unix_now())
        .bind(ids.as_slice())
        .fetch_all(&mut *c)
        .await?;
    if rows.iter().any(|row| !owners.contains(&row.node.owner_id)) {
        return Err(Error::Changed);
    }
    let lens = only(ctx.gate.lenses(c, &[ctx.actor]).await?)?;
    let by_id: HashMap<i64, Held> = rows
        .into_iter()
        .map(|row| {
            let held = Held {
                is_reachable: row.is_reachable,
                is_mount: row.is_mount,
                home: row.home,
                given: Permissions::from_bits(row.held),
                left: Permissions::from_bits(lens.left_of(row.held)),
                node: row.node,
            };
            (held.node.id, held)
        })
        .collect();
    ids.iter()
        .filter_map(|id| by_id.get(id).cloned())
        .collect::<Vec<Held>>()
        .try_into()
        .map_err(|_| Error::NotFound)
}

pub(crate) async fn bump(c: &mut PgConnection, folder: i64, grown: i64) -> Result<()> {
    sqlx::query(BUMP)
        .bind(folder)
        .bind(grown)
        .execute(c)
        .await?;
    Ok(())
}
