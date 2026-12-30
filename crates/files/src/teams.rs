use std::collections::HashMap;

use acloud_base::secret::unix_now;
use acloud_base::{Error, Result, Tx, only};
use sqlx::PgConnection;

use crate::names::validate_name;
use crate::write::{DIR_MIME, INSERT_DIR};
use crate::{Permissions, Usage, homes};

const FOLDERS: &str = include_str!("../sql/teams/folders.sql");
const GROUPS: &str = include_str!("../sql/teams/groups.sql");
const GIVE_GROUP: &str = include_str!("../sql/teams/give_group.sql");
const TAKE_GROUP: &str = include_str!("../sql/teams/take_group.sql");
const RENAME: &str = include_str!("../sql/teams/rename.sql");
const SET_DELETED: &str = include_str!("../sql/teams/set_deleted.sql");
const INSERT: &str = "INSERT INTO team_folders (account_id, node_id, name, created_at)
    VALUES ($1, $2, $3, $4) RETURNING id";
const ACCOUNTS: &str = "SELECT account_id FROM team_folders WHERE id = ANY($1)";
const KNOWN_GROUP: &str = "SELECT id FROM groups WHERE id = $1";
const RENEW: &str = "UPDATE nodes SET etag = fresh_etag() WHERE id = $1";
const PURGE: &str = "DELETE FROM nodes WHERE owner_id = $1";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TeamFolder {
    pub id: i64,
    pub name: String,
    pub node_id: i64,
    pub account_id: i64,
    pub usage: Usage,
    pub created_at: i64,
    pub deleted_at: Option<i64>,
    pub groups: Vec<TeamGroup>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TeamGroup {
    pub group_id: i64,
    pub name: String,
    pub permissions: Permissions,
}

#[derive(Clone, Copy, Debug)]
pub enum Change<'a> {
    Name(&'a str),
    Group(i64, Option<Permissions>),
    Deleted(bool),
}

#[derive(sqlx::FromRow)]
struct FolderRow {
    id: i64,
    name: String,
    node_id: i64,
    account_id: i64,
    #[sqlx(flatten)]
    usage: Usage,
    created_at: i64,
    deleted_at: Option<i64>,
}

#[derive(sqlx::FromRow)]
struct GroupRow {
    team_id: i64,
    group_id: i64,
    name: String,
    permissions: i32,
}

pub async fn list(c: &mut PgConnection) -> Result<Vec<TeamFolder>> {
    load(c, None).await
}

pub async fn find(c: &mut PgConnection, id: i64) -> Result<TeamFolder> {
    only(load(c, Some(id)).await?)
}

pub async fn create(tx: &mut Tx, account: i64, name: &str) -> Result<TeamFolder> {
    let name = validate_name(name)?;
    let root = homes::open(tx, account).await?;
    let c = tx.conn().await?;
    let now = unix_now();
    let node: i64 = sqlx::query_scalar(INSERT_DIR)
        .bind(account)
        .bind(root)
        .bind(&name)
        .bind(DIR_MIME)
        .bind(now)
        .bind(None::<i64>)
        .fetch_one(&mut *c)
        .await?;
    let id: i64 = sqlx::query_scalar(INSERT)
        .bind(account)
        .bind(node)
        .bind(&name)
        .bind(now)
        .fetch_one(&mut *c)
        .await
        .map_err(|error| Error::from(error).or_exists(&name))?;
    find(c, id).await
}

pub async fn change(tx: &mut Tx, id: i64, change: Change<'_>) -> Result<TeamFolder> {
    let folder = held(tx, id).await?;
    let is_restore = matches!(change, Change::Deleted(false));
    if folder.deleted_at.is_some() != is_restore {
        return Err(Error::NotFound);
    }
    let c = tx.conn().await?;
    match change {
        Change::Name(name) => rename(c, &folder, name).await?,
        Change::Group(group, Some(permissions)) => give(c, &folder, group, permissions).await?,
        Change::Group(group, None) => take(c, &folder, group).await?,
        Change::Deleted(is_deleted) => set_deleted(c, &folder, is_deleted).await?,
    }
    find(c, id).await
}

pub async fn purge(tx: &mut Tx, id: i64) -> Result<TeamFolder> {
    let folder = held(tx, id).await?;
    if folder.deleted_at.is_none() {
        return Err(Error::Forbidden);
    }
    tx.change_much().await?;
    sqlx::query(PURGE)
        .bind(folder.account_id)
        .execute(tx.conn().await?)
        .await?;
    Ok(folder)
}

async fn held(tx: &mut Tx, id: i64) -> Result<TeamFolder> {
    tx.hold_found(ACCOUNTS, &[id]).await?;
    find(tx.conn().await?, id).await
}

async fn load(c: &mut PgConnection, id: Option<i64>) -> Result<Vec<TeamFolder>> {
    let rows: Vec<FolderRow> = sqlx::query_as(FOLDERS).bind(id).fetch_all(&mut *c).await?;
    let given: Vec<GroupRow> = sqlx::query_as(GROUPS).bind(id).fetch_all(c).await?;
    let mut groups: HashMap<i64, Vec<TeamGroup>> = HashMap::new();
    for row in given {
        groups.entry(row.team_id).or_default().push(TeamGroup {
            group_id: row.group_id,
            name: row.name,
            permissions: Permissions::from_bits(row.permissions),
        });
    }
    Ok(rows
        .into_iter()
        .map(|row| TeamFolder {
            groups: groups.remove(&row.id).unwrap_or_default(),
            id: row.id,
            name: row.name,
            node_id: row.node_id,
            account_id: row.account_id,
            usage: row.usage,
            created_at: row.created_at,
            deleted_at: row.deleted_at,
        })
        .collect())
}

async fn rename(c: &mut PgConnection, folder: &TeamFolder, name: &str) -> Result<()> {
    let name = validate_name(name)?;
    if name == folder.name {
        return Ok(());
    }
    sqlx::query(RENAME)
        .bind(folder.id)
        .bind(folder.node_id)
        .bind(&name)
        .execute(c)
        .await
        .map_err(|error| Error::from(error).or_exists(&name))?;
    Ok(())
}

async fn give(
    c: &mut PgConnection,
    folder: &TeamFolder,
    group: i64,
    permissions: Permissions,
) -> Result<()> {
    if !permissions.allows(Permissions::READ) {
        return Err(Error::invalid("permissions", "read access is required"));
    }
    sqlx::query(KNOWN_GROUP)
        .bind(group)
        .fetch_one(&mut *c)
        .await?;
    sqlx::query(GIVE_GROUP)
        .bind(folder.id)
        .bind(folder.node_id)
        .bind(folder.account_id)
        .bind(group)
        .bind(permissions.bits())
        .bind(unix_now())
        .execute(&mut *c)
        .await?;
    renew(c, folder).await
}

async fn take(c: &mut PgConnection, folder: &TeamFolder, group: i64) -> Result<()> {
    sqlx::query(TAKE_GROUP)
        .bind(folder.id)
        .bind(folder.node_id)
        .bind(group)
        .execute(&mut *c)
        .await?;
    renew(c, folder).await
}

async fn set_deleted(c: &mut PgConnection, folder: &TeamFolder, is_deleted: bool) -> Result<()> {
    sqlx::query(SET_DELETED)
        .bind(folder.id)
        .bind(folder.node_id)
        .bind(is_deleted.then(unix_now))
        .execute(c)
        .await
        .map_err(|error| Error::from(error).or_exists(&folder.name))?;
    Ok(())
}

async fn renew(c: &mut PgConnection, folder: &TeamFolder) -> Result<()> {
    sqlx::query(RENEW).bind(folder.node_id).execute(c).await?;
    Ok(())
}
