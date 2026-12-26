use sqlx::PgConnection;

use crate::{Error, Result};

const DEFAULT_MAX_NODES: i64 = 5_000_000;

const USAGE: &str = include_str!("../../sql/files/usage.sql");
const NODE_ROOM: &str = include_str!("../../sql/files/node_room.sql");

struct Usage {
    used: i64,
    trashed: i64,
    versions: i64,
    quota: Option<i64>,
}

pub(crate) async fn require_node_room(
    conn: &mut PgConnection,
    owner_id: i64,
    extra: i64,
) -> Result<()> {
    let (count, max): (i64, i64) = sqlx::query_as(NODE_ROOM)
        .bind(owner_id)
        .bind(DEFAULT_MAX_NODES)
        .fetch_one(conn)
        .await?;
    if count.saturating_add(extra) > max {
        return Err(Error::QuotaExceeded);
    }
    Ok(())
}

async fn usage(conn: &mut PgConnection, user_id: i64) -> Result<Usage> {
    let (used, trashed, versions, quota): (i64, i64, i64, Option<i64>) =
        sqlx::query_as(USAGE).bind(user_id).fetch_one(conn).await?;
    Ok(Usage {
        used,
        trashed,
        versions,
        quota,
    })
}

const DROP_OLDEST_VERSIONS: &str = include_str!("../../sql/files/drop_oldest_versions.sql");

async fn quota_error(conn: &mut PgConnection, owner_id: i64) -> Error {
    let name: Result<Option<String>> =
        sqlx::query_scalar("SELECT name FROM team_folders WHERE account_id = $1")
            .bind(owner_id)
            .fetch_optional(conn)
            .await
            .map_err(Error::from);
    match name {
        Ok(Some(name)) => Error::TeamFolderFull(name),
        _ => Error::QuotaExceeded,
    }
}

pub(crate) async fn check_quota(conn: &mut PgConnection, owner_id: i64, extra: i64) -> Result<()> {
    if extra <= 0 {
        return Ok(());
    }
    let usage = usage(conn, owner_id).await?;
    let Some(quota) = usage.quota else {
        return Ok(());
    };
    let committed = usage
        .used
        .saturating_add(usage.trashed)
        .saturating_add(extra);
    if committed > quota {
        return Err(quota_error(conn, owner_id).await);
    }
    let overshoot = committed.saturating_add(usage.versions) - quota;
    if overshoot > 0 {
        sqlx::query(DROP_OLDEST_VERSIONS)
            .bind(owner_id)
            .bind(overshoot)
            .execute(conn)
            .await?;
    }
    Ok(())
}
