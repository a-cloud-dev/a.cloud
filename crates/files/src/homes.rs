use acloud_base::secret::unix_now;
use acloud_base::{Error, Result, Tx};
use sqlx::PgConnection;

use crate::write::DIR_MIME;

const INSERT_ROOT: &str =
    "INSERT INTO nodes (owner_id, name, is_dir, mime, etag, mtime, created_at)
    VALUES ($1, '', TRUE, $2, fresh_etag(), $3, $3) RETURNING id";
const CLOSE: &str = "UPDATE nodes SET trashed_at = $2, etag = fresh_etag()
    WHERE owner_id = $1 AND parent_id IS NULL";
const IS_EMPTY: &str = include_str!("../sql/homes/clear/is_empty.sql");
const CLEAR: [&str; 4] = [
    include_str!("../sql/homes/clear/versions.sql"),
    include_str!("../sql/homes/clear/files.sql"),
    include_str!("../sql/homes/clear/trashed.sql"),
    include_str!("../sql/homes/clear/folders.sql"),
];
const FORGET: [&str; 8] = [
    include_str!("../sql/homes/clear/modified.sql"),
    include_str!("../sql/homes/clear/drafts.sql"),
    include_str!("../sql/homes/clear/activity.sql"),
    include_str!("../sql/homes/clear/comments.sql"),
    include_str!("../sql/homes/clear/given.sql"),
    include_str!("../sql/homes/clear/received.sql"),
    include_str!("../sql/homes/clear/stars.sql"),
    include_str!("../sql/homes/clear/properties.sql"),
];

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
    let parts = [CLEAR.as_slice(), &FORGET].concat();
    if !worked_off(c, &parts, account, most).await? {
        return Ok(false);
    }
    if is_empty(c, account).await? {
        Ok(true)
    } else {
        Err(Error::Changed)
    }
}

pub(crate) async fn forget(c: &mut PgConnection, account: i64, most: i64) -> Result<bool> {
    worked_off(c, &FORGET, account, most).await
}

pub(crate) async fn is_empty(c: &mut PgConnection, account: i64) -> Result<bool> {
    Ok(sqlx::query_scalar(IS_EMPTY)
        .bind(account)
        .fetch_one(c)
        .await?)
}

async fn worked_off(
    c: &mut PgConnection,
    parts: &[&'static str],
    account: i64,
    most: i64,
) -> Result<bool> {
    let mut left = most;
    for part in parts {
        loop {
            let done = sqlx::query(*part)
                .bind(account)
                .bind(left)
                .execute(&mut *c)
                .await?
                .rows_affected();
            left = left.saturating_sub(i64::try_from(done).unwrap_or(i64::MAX));
            if left <= 0 {
                return Ok(false);
            }
            if done == 0 {
                break;
            }
        }
    }
    Ok(true)
}
