use acloud_base::secret::unix_now;
use acloud_base::{Error, Result, Tx};
use sqlx::PgConnection;

use crate::held::bump;
use crate::homes::{forget, is_empty};
use crate::limits::{require_bytes, require_nodes};
use crate::names::{numbered, validate_name};
use crate::write::{DIR_MIME, INSERT_DIR, TRANSFER_COUNTS, first_free};

const IS_OPEN: &str = "SELECT EXISTS (SELECT FROM nodes
    WHERE id = $1 AND owner_id = $2 AND is_dir AND trashed_at IS NULL)";
const CONTENT: &str = include_str!("../sql/homes/content.sql");
const PICK: &str = include_str!("../sql/homes/hand/pick.sql");
const NODES: &str = include_str!("../sql/homes/hand/nodes.sql");
const VERSIONS: &str = include_str!("../sql/homes/hand/versions.sql");
const SHARES: &str = include_str!("../sql/homes/hand/shares.sql");
const SHARES_BACK: &str = include_str!("../sql/homes/hand/shares_back.sql");
const SHARES_RETURNED: &str = include_str!("../sql/homes/hand/shares_returned.sql");
const SHARES_WITH_OWNER: &str = include_str!("../sql/homes/hand/shares_with_owner.sql");
const TAKE_BACK: &str = include_str!("../sql/homes/hand/take_back.sql");
const OWNER: &str = include_str!("../sql/homes/hand/owner.sql");
const ARRIVE: &str = include_str!("../sql/homes/hand/arrive.sql");
const GROW: &str = "UPDATE nodes SET size = size + $2 WHERE id = $1";

#[derive(Clone, Copy, Debug)]
pub struct Receiver {
    pub account: i64,
    pub folder: i64,
}

#[derive(Clone, Copy, Debug)]
pub struct Way {
    pub from: i64,
    pub to: i64,
    pub folder: i64,
}

pub async fn require_room(tx: &mut Tx, from: i64, to: Receiver) -> Result<()> {
    if from == to.account {
        return Err(Error::invalid("target", "choose somebody else"));
    }
    tx.hold(&[from, to.account]).await?;
    let c = tx.conn().await?;
    require_open(c, to).await?;
    let (_, bytes, count) = content(c, from).await?;
    require_bytes(c, to.account, bytes).await?;
    require_nodes(c, to.account, count + 1).await
}

pub async fn wrap(tx: &mut Tx, from: i64, name: &str) -> Result<i64> {
    tx.hold(&[from]).await?;
    let c = tx.conn().await?;
    let (root, ..) = content(c, from).await?;
    let name = free_name(c, root, name).await?;
    Ok(sqlx::query_scalar(INSERT_DIR)
        .bind(from)
        .bind(root)
        .bind(name)
        .bind(DIR_MIME)
        .bind(unix_now())
        .bind(None::<i64>)
        .fetch_one(c)
        .await?)
}

pub async fn step(tx: &mut Tx, way: Way, most: i64) -> Result<bool> {
    tx.hold(&[way.from, way.to]).await?;
    let c = tx.conn().await?;
    let ids: Vec<i64> = sqlx::query_scalar(PICK)
        .bind(way.from)
        .bind(way.folder)
        .bind(most)
        .fetch_all(&mut *c)
        .await?;
    if !ids.is_empty() {
        hand(c, way, &ids).await?;
        return Ok(false);
    }
    sqlx::query(SHARES_BACK)
        .bind(way.from)
        .bind(way.to)
        .execute(&mut *c)
        .await?;
    forget(c, way.from, most).await
}

async fn hand(c: &mut PgConnection, way: Way, ids: &[i64]) -> Result<()> {
    let (nodes, bytes): (i64, i64) = sqlx::query_as(NODES)
        .bind(ids)
        .bind(way.from)
        .bind(way.to)
        .bind(way.folder)
        .fetch_one(&mut *c)
        .await?;
    sqlx::query(GROW)
        .bind(way.folder)
        .bind(bytes)
        .execute(&mut *c)
        .await?;
    belongings(c, ids, (way.from, way.to), nodes, SHARES).await
}

async fn belongings(
    c: &mut PgConnection,
    ids: &[i64],
    (from, to): (i64, i64),
    nodes: i64,
    shares: &'static str,
) -> Result<()> {
    let version_bytes: i64 = sqlx::query_scalar(VERSIONS)
        .bind(ids)
        .bind(to)
        .fetch_one(&mut *c)
        .await?;
    count(c, (from, to), nodes, version_bytes).await?;
    sqlx::query(shares)
        .bind(ids)
        .bind(from)
        .bind(to)
        .execute(c)
        .await?;
    Ok(())
}

pub async fn take_back(tx: &mut Tx, account: i64, from: i64, most: i64) -> Result<bool> {
    tx.hold(&[account, from]).await?;
    let c = tx.conn().await?;
    let ids: Vec<i64> = sqlx::query_scalar(TAKE_BACK)
        .bind(account)
        .bind(from)
        .bind(most)
        .fetch_all(&mut *c)
        .await?;
    let taken = sqlx::query(OWNER)
        .bind(&ids)
        .bind(from)
        .bind(account)
        .execute(&mut *c)
        .await?;
    let nodes = i64::try_from(taken.rows_affected()).unwrap_or(i64::MAX);
    belongings(c, &ids, (from, account), nodes, SHARES_RETURNED).await?;
    Ok(ids.is_empty())
}

pub async fn arrive(tx: &mut Tx, way: Way, to: Receiver, name: &str) -> Result<()> {
    tx.hold(&[way.from, way.to]).await?;
    let c = tx.conn().await?;
    require_open(c, to).await?;
    let name = free_name(c, to.folder, name).await?;
    let size: i64 = sqlx::query_scalar(ARRIVE)
        .bind(way.folder)
        .bind(way.to)
        .bind(to.folder)
        .bind(name)
        .fetch_one(&mut *c)
        .await?;
    count(c, (way.from, way.to), 1, 0).await?;
    bump(c, to.folder, size).await?;
    sqlx::query(SHARES_WITH_OWNER)
        .bind(way.to)
        .execute(&mut *c)
        .await?;
    if is_empty(c, way.from).await? {
        Ok(())
    } else {
        Err(Error::Changed)
    }
}

async fn content(c: &mut PgConnection, account: i64) -> Result<(i64, i64, i64)> {
    Ok(sqlx::query_as(CONTENT).bind(account).fetch_one(c).await?)
}

async fn require_open(c: &mut PgConnection, to: Receiver) -> Result<()> {
    let is_open: bool = sqlx::query_scalar(IS_OPEN)
        .bind(to.folder)
        .bind(to.account)
        .fetch_one(c)
        .await?;
    if is_open {
        Ok(())
    } else {
        Err(Error::NotFound)
    }
}

async fn free_name(c: &mut PgConnection, folder: i64, name: &str) -> Result<String> {
    let wanted = numbered(&validate_name(name)?, false);
    first_free(c, folder, wanted).await
}

async fn count(
    c: &mut PgConnection,
    (from, to): (i64, i64),
    nodes: i64,
    version_bytes: i64,
) -> Result<()> {
    sqlx::query(TRANSFER_COUNTS)
        .bind(to)
        .bind(from)
        .bind(nodes)
        .bind(version_bytes)
        .execute(c)
        .await?;
    Ok(())
}
