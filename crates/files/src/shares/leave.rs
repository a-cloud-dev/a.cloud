use acloud_base::secret::unix_now;
use acloud_base::{Error, Result};
use sqlx::PgConnection;

const DELETE_USER_SHARE: &str = include_str!("../../sql/shares/delete_user_share.sql");
const HAS_GROUP_SHARE: &str = include_str!("../../sql/shares/has_group_share.sql");
const PRUNE: &str = include_str!("../../sql/shares/prune_resharers.sql");
const MEMBERS: &str = "SELECT DISTINCT user_id FROM group_members WHERE group_id = ANY($1)";
const MAX_RESHARE_DEPTH: usize = 8;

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
    prune_resharers(c, vec![person]).await
}

pub(super) async fn prune_resharers(c: &mut PgConnection, mut affected: Vec<i64>) -> Result<()> {
    for _ in 0..MAX_RESHARE_DEPTH {
        if affected.is_empty() {
            return Ok(());
        }
        let removed: Vec<(Option<i64>, Option<i64>)> = sqlx::query_as(PRUNE)
            .bind(&affected)
            .bind(unix_now())
            .fetch_all(&mut *c)
            .await?;
        let groups: Vec<i64> = removed.iter().filter_map(|(_, group)| *group).collect();
        affected = removed.iter().filter_map(|(person, _)| *person).collect();
        if !groups.is_empty() {
            let members: Vec<i64> = sqlx::query_scalar(MEMBERS)
                .bind(groups)
                .fetch_all(&mut *c)
                .await?;
            affected.extend(members);
        }
    }
    Ok(())
}
