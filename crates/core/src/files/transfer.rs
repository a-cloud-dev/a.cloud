use sqlx::PgConnection;

use super::Files;
use super::limits::require_node_room;
use super::txn::bump;
use super::write::check_quota;
use crate::secret::unix_now;
use crate::{Error, Result};
use acloud_files::names::{validate_name, with_suffix};

const DIR_MIME: &str = "httpd/unix-directory";
const MAX_SUFFIX: usize = 50;

const SOURCE_ROOT: &str = include_str!("../../sql/files/account_root.sql");
const INSERT_DIR: &str = include_str!("../../sql/files/insert_dir.sql");
const TAKEN_NAMES: &str = include_str!("../../sql/files/taken_names.sql");
const REPARENT: &str = include_str!("../../sql/files/account_reparent.sql");
const REOWN_NODES: &str = include_str!("../../sql/files/account_reown_nodes.sql");
const REOWN_VERSIONS: &str = include_str!("../../sql/files/account_reown_versions.sql");
const TRANSFER_COUNTS: &str = include_str!("../../sql/files/transfer_counts.sql");
const REOWN_SHARES: &str = include_str!("../../sql/files/account_reown_shares.sql");
const EMPTY_ROOT: &str = include_str!("../../sql/files/account_empty_root.sql");

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Moved {
    pub nodes: i64,
    pub bytes: i64,
    pub container_id: i64,
}

fn candidates(base: &str) -> Vec<String> {
    let mut names = vec![base.to_owned()];
    names.extend((2..=MAX_SUFFIX).map(|number| with_suffix(base, &format!(" {number}"))));
    names
}

pub(super) async fn free_name(
    conn: &mut PgConnection,
    parent_id: i64,
    label: &str,
) -> Result<String> {
    let wanted = candidates(&validate_name(label)?);
    first_free(conn, parent_id, label, wanted).await
}

async fn first_free(
    conn: &mut PgConnection,
    parent_id: i64,
    label: &str,
    wanted: Vec<String>,
) -> Result<String> {
    let taken: Vec<String> = sqlx::query_scalar(TAKEN_NAMES)
        .bind(parent_id)
        .bind(&wanted)
        .fetch_all(&mut *conn)
        .await?;
    wanted
        .into_iter()
        .find(|name| !taken.contains(name))
        .ok_or_else(|| Error::AlreadyExists(label.to_owned()))
}

async fn open_container(
    conn: &mut PgConnection,
    from_owner: i64,
    to_owner: i64,
    to_parent: i64,
    label: &str,
) -> Result<(i64, i64, i64)> {
    let (root_id, bytes): (i64, i64) = sqlx::query_as(SOURCE_ROOT)
        .bind(from_owner)
        .fetch_one(&mut *conn)
        .await?;
    check_quota(conn, to_owner, bytes).await?;
    let count: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM nodes WHERE owner_id = $1 AND parent_id IS NOT NULL",
    )
    .bind(from_owner)
    .fetch_one(&mut *conn)
    .await?;
    require_node_room(conn, to_owner, count + 1).await?;
    let name = free_name(conn, to_parent, label).await?;
    let container_id: i64 = sqlx::query_scalar(INSERT_DIR)
        .bind(to_owner)
        .bind(to_parent)
        .bind(&name)
        .bind(DIR_MIME)
        .bind(unix_now())
        .bind(None::<i64>)
        .fetch_one(&mut *conn)
        .await?;
    Ok((root_id, bytes, container_id))
}

pub(crate) async fn move_account_tree(
    conn: &mut PgConnection,
    from_owner: i64,
    to_owner: i64,
    to_parent: i64,
    label: &str,
) -> Result<Moved> {
    let (root_id, bytes, container_id) =
        open_container(conn, from_owner, to_owner, to_parent, label).await?;
    sqlx::query(REPARENT)
        .bind(root_id)
        .bind(container_id)
        .execute(&mut *conn)
        .await?;
    let moved: i64 = sqlx::query_scalar(REOWN_NODES)
        .bind(from_owner)
        .bind(to_owner)
        .fetch_one(&mut *conn)
        .await?;
    let version_bytes: i64 = sqlx::query_scalar(REOWN_VERSIONS)
        .bind(from_owner)
        .bind(to_owner)
        .fetch_one(&mut *conn)
        .await?;
    sqlx::query(TRANSFER_COUNTS)
        .bind(to_owner)
        .bind(from_owner)
        .bind(moved)
        .bind(version_bytes)
        .execute(&mut *conn)
        .await?;
    sqlx::query(REOWN_SHARES)
        .bind(from_owner)
        .bind(to_owner)
        .execute(&mut *conn)
        .await?;
    sqlx::query(EMPTY_ROOT)
        .bind(root_id)
        .execute(&mut *conn)
        .await?;
    bump(conn, container_id, bytes).await?;
    Ok(Moved {
        nodes: moved,
        bytes,
        container_id,
    })
}

fn numbered(label: &str) -> Vec<String> {
    let (stem, ending) = match label.rfind('.') {
        Some(dot) if dot > 0 => label.split_at(dot),
        _ => (label, ""),
    };
    let mut names = vec![label.to_owned()];
    names.extend((2..=MAX_SUFFIX).map(|number| format!("{stem} {number}{ending}")));
    names
}

impl Files {
    pub async fn unused_name(&self, user_id: i64, parent_id: i64, label: &str) -> Result<String> {
        self.find(user_id, parent_id).await?;
        let wanted = numbered(&validate_name(label)?);
        let mut conn = self.db.acquire().await?;
        first_free(&mut conn, parent_id, label, wanted).await
    }
}
