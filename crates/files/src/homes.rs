use acloud_base::secret::unix_now;
use acloud_base::{Error, Result, Tx};
use sqlx::PgConnection;

use crate::held::bump;
use crate::limits::{require_bytes, require_nodes};
use crate::names::{numbered, validate_name};
use crate::write::{DIR_MIME, INSERT_DIR, TRANSFER_COUNTS, first_free};

const INSERT_ROOT: &str =
    "INSERT INTO nodes (owner_id, name, is_dir, mime, etag, mtime, created_at)
    VALUES ($1, '', TRUE, $2, fresh_etag(), $3, $3) RETURNING id";
const IS_OPEN: &str = "SELECT EXISTS (SELECT FROM nodes
    WHERE id = $1 AND owner_id = $2 AND is_dir AND trashed_at IS NULL)";
const CONTENT: &str = include_str!("../sql/homes/content.sql");
const HANG: &str = include_str!("../sql/homes/hang.sql");
const TAKE_NODES: &str = include_str!("../sql/homes/take_nodes.sql");
const TAKE_VERSIONS: &str = include_str!("../sql/homes/take_versions.sql");
const TAKE_SHARES: &str = include_str!("../sql/homes/take_shares.sql");
const EMPTY: &str = include_str!("../sql/homes/empty.sql");

const CLOSE: &str = "UPDATE nodes SET trashed_at = $2, etag = fresh_etag()
    WHERE owner_id = $1 AND parent_id IS NULL";
const IS_EMPTY: &str = include_str!("../sql/homes/clear/is_empty.sql");
const CLEAR: [&str; 12] = [
    include_str!("../sql/homes/clear/versions.sql"),
    include_str!("../sql/homes/clear/files.sql"),
    include_str!("../sql/homes/clear/trashed.sql"),
    include_str!("../sql/homes/clear/folders.sql"),
    include_str!("../sql/homes/clear/modified.sql"),
    include_str!("../sql/homes/clear/drafts.sql"),
    include_str!("../sql/homes/clear/activity.sql"),
    include_str!("../sql/homes/clear/comments.sql"),
    include_str!("../sql/homes/clear/given.sql"),
    include_str!("../sql/homes/clear/received.sql"),
    include_str!("../sql/homes/clear/stars.sql"),
    include_str!("../sql/homes/clear/properties.sql"),
];

#[derive(Clone, Copy, Debug)]
pub struct Handover<'a> {
    pub from: i64,
    pub to: i64,
    pub folder: i64,
    pub name: &'a str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Moved {
    pub folder: i64,
    pub nodes: i64,
    pub bytes: i64,
}

pub async fn open(tx: &mut Tx, account: i64) -> Result<i64> {
    Ok(sqlx::query_scalar(INSERT_ROOT)
        .bind(account)
        .bind(DIR_MIME)
        .bind(unix_now())
        .fetch_one(tx.conn().await?)
        .await?)
}

pub async fn close(tx: &mut Tx, account: i64) -> Result<()> {
    tx.hold(&[account]).await?;
    sqlx::query(CLOSE)
        .bind(account)
        .bind(unix_now())
        .execute(tx.conn().await?)
        .await?;
    Ok(())
}

pub async fn clear(tx: &mut Tx, account: i64, most: i64) -> Result<bool> {
    tx.hold(&[account]).await?;
    let c = tx.conn().await?;
    let mut left = most;
    for part in CLEAR {
        loop {
            let cleared = sqlx::query(part)
                .bind(account)
                .bind(left)
                .execute(&mut *c)
                .await?
                .rows_affected();
            left = left.saturating_sub(i64::try_from(cleared).unwrap_or(i64::MAX));
            if left <= 0 {
                return Ok(false);
            }
            if cleared == 0 {
                break;
            }
        }
    }
    if sqlx::query_scalar(IS_EMPTY)
        .bind(account)
        .fetch_one(c)
        .await?
    {
        Ok(true)
    } else {
        Err(Error::Changed)
    }
}

pub async fn hand_over(tx: &mut Tx, handover: &Handover<'_>) -> Result<Moved> {
    let Handover { from, to, .. } = *handover;
    if from == to {
        return Err(Error::invalid("target", "choose somebody else"));
    }
    tx.hold(&[from, to]).await?;
    let c = tx.conn().await?;
    let (root, bytes, count): (i64, i64, i64) = sqlx::query_as(CONTENT)
        .bind(from)
        .fetch_one(&mut *c)
        .await?;
    require_bytes(c, to, bytes).await?;
    require_nodes(c, to, count + 1).await?;
    let folder = receiving_folder(c, handover).await?;
    sqlx::query(HANG)
        .bind(root)
        .bind(folder)
        .execute(&mut *c)
        .await?;
    let nodes = take_all(c, from, to).await?;
    sqlx::query(EMPTY).bind(root).execute(&mut *c).await?;
    bump(c, folder, bytes).await?;
    Ok(Moved {
        folder,
        nodes,
        bytes,
    })
}

async fn receiving_folder(c: &mut PgConnection, handover: &Handover<'_>) -> Result<i64> {
    let is_open: bool = sqlx::query_scalar(IS_OPEN)
        .bind(handover.folder)
        .bind(handover.to)
        .fetch_one(&mut *c)
        .await?;
    if !is_open {
        return Err(Error::NotFound);
    }
    let wanted = numbered(&validate_name(handover.name)?, false);
    let name = first_free(c, handover.folder, wanted).await?;
    Ok(sqlx::query_scalar(INSERT_DIR)
        .bind(handover.to)
        .bind(handover.folder)
        .bind(name)
        .bind(DIR_MIME)
        .bind(unix_now())
        .bind(None::<i64>)
        .fetch_one(c)
        .await?)
}

async fn take_all(c: &mut PgConnection, from: i64, to: i64) -> Result<i64> {
    let nodes: i64 = sqlx::query_scalar(TAKE_NODES)
        .bind(from)
        .bind(to)
        .fetch_one(&mut *c)
        .await?;
    let version_bytes: i64 = sqlx::query_scalar(TAKE_VERSIONS)
        .bind(from)
        .bind(to)
        .fetch_one(&mut *c)
        .await?;
    sqlx::query(TRANSFER_COUNTS)
        .bind(to)
        .bind(from)
        .bind(nodes)
        .bind(version_bytes)
        .execute(&mut *c)
        .await?;
    sqlx::query(TAKE_SHARES)
        .bind(from)
        .bind(to)
        .execute(c)
        .await?;
    Ok(nodes)
}
