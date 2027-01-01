use acloud_base::secret::unix_now;
use acloud_base::{Db, Error, Result, Tx};
use sqlx::PgConnection;

use crate::sql::query;

query!(PRUNE, "shares/prune_resharers.sql");

const DELETE_USER_SHARE: &str = include_str!("../../sql/shares/delete_user_share.sql");
const HAS_GROUP_SHARE: &str = include_str!("../../sql/shares/has_group_share.sql");
const EXPIRE: &str = include_str!("../../sql/shares/expire.sql");
const EXPIRED_AT_ONCE: i64 = 1000;
const MOST_ROUNDS: usize = 100;
const MAX_RESHARE_DEPTH: usize = 8;

#[derive(sqlx::FromRow)]
pub(super) struct Receiver {
    pub user_id: Option<i64>,
    pub group_id: Option<i64>,
}

pub(crate) async fn leave(c: &mut PgConnection, person: i64, node: i64) -> Result<()> {
    let removed = sqlx::query(DELETE_USER_SHARE)
        .bind(person)
        .bind(node)
        .execute(&mut *c)
        .await?;
    if removed.rows_affected() == 0 {
        let is_group_share: bool = sqlx::query_scalar(HAS_GROUP_SHARE)
            .bind(person)
            .bind(node)
            .bind(unix_now())
            .fetch_one(c)
            .await?;
        return Err(if is_group_share {
            Error::Forbidden
        } else {
            Error::NotFound
        });
    }
    let left = Receiver {
        user_id: Some(person),
        group_id: None,
    };
    end_reshares(c, vec![left]).await
}

pub async fn sweep(tx: &mut Tx) -> Result<u64> {
    let c = tx.conn().await?;
    let expired: Vec<Receiver> = sqlx::query_as(EXPIRE)
        .bind(unix_now())
        .bind(EXPIRED_AT_ONCE)
        .fetch_all(&mut *c)
        .await?;
    let count = expired.len() as u64;
    end_reshares(c, expired).await?;
    Ok(count)
}

pub async fn sweep_all(db: &Db) -> Result<u64> {
    let mut total = 0;
    for _ in 0..MOST_ROUNDS {
        let mut tx = db.begin();
        let ended = sweep(&mut tx).await?;
        tx.commit().await?;
        if ended == 0 {
            break;
        }
        total += ended;
    }
    Ok(total)
}

pub(super) async fn end_reshares(c: &mut PgConnection, mut lost: Vec<Receiver>) -> Result<()> {
    for _ in 0..MAX_RESHARE_DEPTH {
        let people: Vec<i64> = lost.iter().filter_map(|one| one.user_id).collect();
        let groups: Vec<i64> = lost.iter().filter_map(|one| one.group_id).collect();
        if people.is_empty() && groups.is_empty() {
            return Ok(());
        }
        lost = sqlx::query_as(PRUNE.as_str())
            .bind(people)
            .bind(groups)
            .bind(unix_now())
            .fetch_all(&mut *c)
            .await?;
    }
    Ok(())
}
