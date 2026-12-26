use acloud_base::{Ctx, Error, Result};
use sqlx::PgConnection;

use crate::seen::reachable;
use crate::usage;

const DEPTH: &str = include_str!("../sql/write/depth_of.sql");
const HEIGHT: &str = include_str!("../sql/write/height_of.sql");
const TREE_SIZE: &str = include_str!("../sql/write/tree_size.sql");
const NODE_ROOM: &str = include_str!("../sql/write/node_room.sql");
const DROP_OLDEST_VERSIONS: &str = include_str!("../sql/write/drop_oldest_versions.sql");
const TEAM_NAME: &str = "SELECT name FROM team_folders WHERE account_id = $1";
const MAX_DEPTH: i64 = 100;
const DEFAULT_MAX_NODES: i64 = 5_000_000;

pub(crate) async fn depth_of(c: &mut PgConnection, node: i64) -> Result<i64> {
    Ok(sqlx::query_scalar(DEPTH).bind(node).fetch_one(c).await?)
}

pub(crate) async fn require_depth(c: &mut PgConnection, parent: i64, height: i64) -> Result<()> {
    if depth_of(c, parent).await? + 1 + height > MAX_DEPTH {
        return Err(Error::invalid("name", "folders are nested too deeply"));
    }
    Ok(())
}

pub(crate) async fn require_tree_depth(c: &mut PgConnection, parent: i64, tree: i64) -> Result<()> {
    let height: i64 = sqlx::query_scalar(HEIGHT)
        .bind(tree)
        .bind(MAX_DEPTH)
        .fetch_one(&mut *c)
        .await?;
    require_depth(c, parent, height).await
}

pub(crate) async fn tree_size(c: &mut PgConnection, node: i64, most: i64) -> Result<i64> {
    Ok(sqlx::query_scalar(TREE_SIZE)
        .bind(node)
        .bind(most)
        .fetch_one(c)
        .await?)
}

pub(crate) async fn require_nodes(c: &mut PgConnection, owner: i64, more: i64) -> Result<()> {
    let (count, most): (i64, i64) = sqlx::query_as(NODE_ROOM)
        .bind(owner)
        .bind(DEFAULT_MAX_NODES)
        .fetch_one(c)
        .await?;
    if count.saturating_add(more) > most {
        return Err(Error::QuotaExceeded);
    }
    Ok(())
}

pub(crate) async fn require_bytes(c: &mut PgConnection, owner: i64, more: i64) -> Result<()> {
    if more <= 0 {
        return Ok(());
    }
    let usage = usage(c, &[owner]).await?;
    let usage = usage.get(&owner).ok_or(Error::NotFound)?;
    let Some(quota) = usage.quota else {
        return Ok(());
    };
    let committed = usage
        .used
        .saturating_add(usage.trashed)
        .saturating_add(more);
    if committed > quota {
        return Err(full(c, owner).await?);
    }
    let overshoot = committed.saturating_add(usage.versions) - quota;
    if overshoot > 0 {
        sqlx::query(DROP_OLDEST_VERSIONS)
            .bind(owner)
            .bind(overshoot)
            .execute(c)
            .await?;
    }
    Ok(())
}

pub async fn no_room(c: &mut PgConnection, ctx: &Ctx<'_>, folder: i64) -> Result<Error> {
    let seen = reachable(c, ctx.require_person()?, folder).await?;
    full(c, seen.owner_id).await
}

async fn full(c: &mut PgConnection, owner: i64) -> Result<Error> {
    let team: Option<String> = sqlx::query_scalar(TEAM_NAME)
        .bind(owner)
        .fetch_optional(c)
        .await?;
    Ok(team.map_or(Error::QuotaExceeded, Error::TeamFolderFull))
}
