use std::collections::{BTreeMap, HashSet};

use acloud_base::audit::{Event, Outcome, append};
use acloud_base::secret::unix_now;
use acloud_base::{Ctx, Error, Result, Tx, only};
use sqlx::PgConnection;

use crate::held::{Held, bump, load, owners};
use crate::history::record;
use crate::limits::require_tree_depth;
use crate::locks::{Spot, require_free};
use crate::names::restored_candidates;
use crate::write::first_free;
use crate::{Entry, Node, Permissions, Which, find, shares};

const TRASH_NODE: &str = "UPDATE nodes SET trashed_at = $2, etag = fresh_etag() WHERE id = $1";
const DESTINATION: &str = include_str!("../sql/trash/restore_destination.sql");
const RESTORE_NODE: &str = include_str!("../sql/trash/restore_node.sql");
const PURGE_TREE: &str = include_str!("../sql/trash/purge_tree.sql");
const TEAM_RIGHTS: &str = include_str!("../sql/trash/team_rights.sql");
const EMPTY: &str = "DELETE FROM nodes n WHERE owner_id = $1 AND trashed_at IS NOT NULL
    AND NOT ((SELECT receives_files($1)) AND waits_for($1, n.id))";

pub async fn trash(tx: &mut Tx, ctx: &Ctx<'_>, ids: &[i64]) -> Result<()> {
    let owners = owners(tx, ids).await?;
    let c = tx.conn().await?;
    for id in ids {
        let [held] = load(c, ctx, &owners, [*id]).await?;
        trash_one(c, ctx, &held).await?;
    }
    Ok(())
}

async fn trash_one(c: &mut PgConnection, ctx: &Ctx<'_>, held: &Held) -> Result<()> {
    let person = ctx.require_person()?;
    let node = &held.node;
    held.require(Permissions::READ)?;
    if node.trashed_at.is_some() || !held.is_reachable && node.owner_id != person {
        return Err(Error::NotFound);
    }
    if node.parent_id.is_none() {
        return Err(Error::Forbidden);
    }
    if held.is_mount {
        return shares::leave(c, person, node.id).await;
    }
    held.require(Permissions::DELETE)?;
    require_free(c, ctx, &[Spot::Tree(node.id)]).await?;
    move_to_trash(c, node).await?;
    record(c, node.id, person, "trashed", None).await
}

pub(crate) async fn move_to_trash(c: &mut PgConnection, node: &Node) -> Result<()> {
    sqlx::query(TRASH_NODE)
        .bind(node.id)
        .bind(unix_now())
        .execute(&mut *c)
        .await?;
    match node.parent_id {
        Some(parent) => bump(c, parent, -node.size).await,
        None => Ok(()),
    }
}

pub async fn restore(tx: &mut Tx, ctx: &Ctx<'_>, ids: &[i64]) -> Result<Vec<Entry>> {
    let owners = owners(tx, ids).await?;
    let c = tx.conn().await?;
    for id in ids {
        let [held] = load(c, ctx, &owners, [*id]).await?;
        let node = held.node;
        if node.trashed_at.is_none() {
            return Err(Error::NotFound);
        }
        require_bin(c, ctx, held.home, Permissions::UPDATE).await?;
        restore_one(c, ctx.require_person()?, &node).await?;
    }
    find(c, ctx, Which::Ids(ids)).await
}

async fn restore_one(c: &mut PgConnection, person: i64, node: &Node) -> Result<()> {
    let folder: i64 = sqlx::query_scalar(DESTINATION)
        .bind(node.parent_id)
        .bind(node.owner_id)
        .fetch_one(&mut *c)
        .await?;
    if node.is_dir {
        require_tree_depth(c, folder, node.id).await?;
    }
    let name = first_free(c, folder, restored_candidates(&node.name)).await?;
    sqlx::query(RESTORE_NODE)
        .bind(node.id)
        .bind(folder)
        .bind(name)
        .bind(person)
        .execute(&mut *c)
        .await?;
    bump(c, folder, node.size).await?;
    record(c, node.id, person, "restored", None).await
}

pub async fn empty_my_trash(tx: &mut Tx, ctx: &Ctx<'_>) -> Result<()> {
    let person = ctx.require_person()?;
    tx.hold(&[person]).await?;
    let c = tx.conn().await?;
    require_bin(c, ctx, person, Permissions::DELETE).await?;
    let gone = sqlx::query(EMPTY).bind(person).execute(&mut *c).await?;
    if gone.rows_affected() == 0 {
        return Ok(());
    }
    let count = BTreeMap::from([("items".to_owned(), gone.rows_affected().to_string())]);
    let emptied = Event::new(Some(person), "file.trash_empty", Outcome::Ok).with(count);
    append(c, &[emptied]).await
}

pub async fn purge(tx: &mut Tx, ctx: &Ctx<'_>, ids: &[i64]) -> Result<()> {
    let owners = owners(tx, ids).await?;
    let c = tx.conn().await?;
    let mut allowed: HashSet<i64> = HashSet::new();
    for id in ids {
        let [held] = load(c, ctx, &owners, [*id]).await?;
        if held.node.trashed_at.is_none() {
            return Err(Error::NotFound);
        }
        if allowed.insert(held.home) {
            require_bin(c, ctx, held.home, Permissions::DELETE).await?;
        }
        sqlx::query(PURGE_TREE).bind(id).execute(&mut *c).await?;
        let person = ctx.require_person()?;
        let gone = Event::new(Some(person), "file.purge", Outcome::Ok).about(
            "file",
            &id.to_string(),
            &held.node.name,
        );
        append(c, &[gone]).await?;
    }
    Ok(())
}

pub async fn may_restore(c: &mut PgConnection, ctx: &Ctx<'_>, owner: i64) -> Result<bool> {
    match require_bin(c, ctx, owner, Permissions::UPDATE).await {
        Ok(()) => Ok(true),
        Err(Error::NotFound | Error::Forbidden) => Ok(false),
        Err(error) => Err(error),
    }
}

async fn require_bin(
    c: &mut PgConnection,
    ctx: &Ctx<'_>,
    owner: i64,
    needed: Permissions,
) -> Result<()> {
    let given = bin_rights(c, ctx.require_person()?, owner).await?;
    if !given.allows(Permissions::DELETE) {
        return Err(Error::NotFound);
    }
    let lens = only(ctx.gate.lenses(c, &[ctx.actor]).await?)?;
    Permissions::from_bits(lens.left_of(given.bits())).require(needed)
}

async fn bin_rights(c: &mut PgConnection, person: i64, owner: i64) -> Result<Permissions> {
    if owner == person {
        return Ok(Permissions::ALL);
    }
    let held: Option<i32> = sqlx::query_scalar(TEAM_RIGHTS)
        .bind(person)
        .bind(unix_now())
        .bind(owner)
        .fetch_optional(c)
        .await?;
    Ok(Permissions::from_bits(held.unwrap_or_default()))
}
