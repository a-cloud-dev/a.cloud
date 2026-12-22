use sqlx::{PgConnection, PgPool};

use crate::secret::unix_now;
use crate::{Error, Result};

const MAX_RESHARE_DEPTH: usize = 8;

const DELETE_USER_SHARE: &str = include_str!("../../sql/shares/delete_user_share.sql");

const HAS_GROUP_SHARE: &str = include_str!("../../sql/shares/has_group_share.sql");

const PRUNE: &str = include_str!("../../sql/shares/prune_resharers.sql");

const EXPIRE: &str = include_str!("../../sql/shares/expire.sql");

pub(crate) async fn leave_in(conn: &mut PgConnection, user_id: i64, node_id: i64) -> Result<()> {
    let removed = sqlx::query(DELETE_USER_SHARE)
        .bind(user_id)
        .bind(node_id)
        .execute(&mut *conn)
        .await?;
    if removed.rows_affected() == 0 {
        let is_group_share: bool = sqlx::query_scalar(HAS_GROUP_SHARE)
            .bind(user_id)
            .bind(node_id)
            .bind(unix_now())
            .fetch_one(&mut *conn)
            .await?;
        return Err(if is_group_share {
            Error::Forbidden
        } else {
            Error::NotFound
        });
    }
    prune_resharers(conn, vec![user_id]).await
}

pub(super) async fn expire_batch(db: &PgPool) -> Result<u64> {
    let mut tx = db.begin().await?;
    let removed: Vec<(Option<i64>, Option<i64>)> = sqlx::query_as(EXPIRE)
        .bind(unix_now())
        .bind(crate::batches::BATCH)
        .fetch_all(&mut *tx)
        .await?;
    if removed.is_empty() {
        return Ok(0);
    }
    let groups: Vec<i64> = removed.iter().filter_map(|(_, group)| *group).collect();
    let mut affected: Vec<i64> = removed.iter().filter_map(|(user, _)| *user).collect();
    affected.extend(members_of(&mut tx, &groups).await?);
    prune_resharers(&mut tx, affected).await?;
    crate::editing::announce_permissions(&mut tx).await?;
    tx.commit().await?;
    Ok(u64::try_from(removed.len()).unwrap_or(0))
}

pub(crate) async fn prune_resharers(conn: &mut PgConnection, mut affected: Vec<i64>) -> Result<()> {
    for _ in 0..MAX_RESHARE_DEPTH {
        if affected.is_empty() {
            return Ok(());
        }
        let removed: Vec<(Option<i64>, Option<i64>)> = sqlx::query_as(PRUNE)
            .bind(&affected)
            .bind(unix_now())
            .fetch_all(&mut *conn)
            .await?;
        let groups: Vec<i64> = removed.iter().filter_map(|(_, group)| *group).collect();
        let mut next: Vec<i64> = removed.iter().filter_map(|(user, _)| *user).collect();
        next.extend(members_of(conn, &groups).await?);
        affected = next;
    }
    Ok(())
}

pub(crate) async fn members_of(conn: &mut PgConnection, groups: &[i64]) -> Result<Vec<i64>> {
    if groups.is_empty() {
        return Ok(Vec::new());
    }
    Ok(
        sqlx::query_scalar("SELECT DISTINCT user_id FROM group_members WHERE group_id = ANY($1)")
            .bind(groups)
            .fetch_all(conn)
            .await?,
    )
}
