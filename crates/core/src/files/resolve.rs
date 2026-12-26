use sqlx::PgConnection;

use super::read::with_root_etag;
use super::rows::EntryRow;
use super::{Entry, Files, mounts, sql};
use crate::secret::unix_now;
use crate::{Error, Result};
use acloud_files::names::normalize_all;

pub(crate) async fn resolve(
    conn: &mut PgConnection,
    user_id: i64,
    path: &[String],
) -> Result<Entry> {
    let path = &normalize_all(path)[..];
    let own: Option<EntryRow> = sqlx::query_as(sql::WALK_FROM_ROOT.as_str())
        .bind(user_id)
        .bind(path)
        .fetch_optional(&mut *conn)
        .await?;
    if let Some(row) = own {
        return with_root_etag(conn, user_id, row.into_entry()).await;
    }
    let (first, rest) = path.split_first().ok_or(Error::NotFound)?;
    let mount = mounts::load(conn, user_id)
        .await?
        .into_iter()
        .find(|entry| &entry.name == first)
        .ok_or(Error::NotFound)?;
    if rest.is_empty() {
        return Ok(mount);
    }
    let row: EntryRow = sqlx::query_as(sql::WALK_FROM_NODE.as_str())
        .bind(user_id)
        .bind(unix_now())
        .bind(mount.node.id)
        .bind(rest)
        .fetch_one(conn)
        .await?;
    if row.permissions == 0 {
        return Err(Error::NotFound);
    }
    Ok(row.into_entry())
}

impl Files {
    pub async fn resolve(&self, user_id: i64, path: &[String]) -> Result<Entry> {
        let entry = resolve(&mut *self.db.acquire().await?, user_id, path).await?;
        self.lensed(user_id, vec![entry])
            .await?
            .pop()
            .ok_or(Error::NotFound)
    }
}
