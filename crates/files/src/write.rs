use acloud_base::secret::unix_now;
use acloud_base::{Ctx, Error, Result, Tx};
use sqlx::PgConnection;

use crate::blobs::StoredBlob;
use crate::held::{bump, load, owners};
use crate::locks::{Spot, require_free};
use crate::sql::query;
use crate::{Entry, Node, Permissions, Which, find};

mod folders;
mod put;
mod relocate;

pub use folders::create_folders;
pub use put::{put, require_admitted, require_writable};
pub use relocate::relocate;

query!(CHILD, "write/child.sql");

pub(crate) const DIR_MIME: &str = "httpd/unix-directory";
pub(crate) const INSERT_DIR: &str = include_str!("../sql/write/insert_dir.sql");
pub(crate) const TRANSFER_COUNTS: &str = include_str!("../sql/write/transfer_counts.sql");
const TAKEN_NAMES: &str = include_str!("../sql/write/taken_names.sql");
const STAR: &str = include_str!("../sql/write/star.sql");
const UNSTAR: &str = "DELETE FROM stars WHERE user_id = $1 AND node_id = ANY($2)";
const TOUCH: &str = "UPDATE nodes SET mtime = $2, etag = fresh_etag() WHERE id = $1";

#[derive(Clone, Copy, Debug)]
pub enum To<'a> {
    File(i64),
    Folder {
        id: i64,
        name: &'a str,
        clash: Clash,
    },
}

#[derive(Clone, Copy, Debug)]
pub enum Clash {
    Refuse,
    Reuse,
    Rename,
}

#[derive(Clone, Debug)]
pub struct Put<'a> {
    pub to: To<'a>,
    pub blob: &'a StoredBlob,
    pub mtime: Option<i64>,
    pub checksum: Option<&'a str>,
    pub condition: Condition<'a>,
    pub draft: Option<Draft>,
}

#[derive(Clone, Copy, Debug)]
pub enum Condition<'a> {
    None,
    EtagIs(&'a str),
}

#[derive(Clone, Copy, Debug)]
pub struct Draft {
    pub is_checkpoint: bool,
    pub window_seconds: i64,
}

#[derive(Clone, Debug)]
pub struct Written {
    pub entry: Entry,
    pub is_created: bool,
}

#[derive(Clone, Copy, Debug)]
pub enum Relocation {
    Move,
    Copy,
}

#[derive(Clone, Copy, Debug)]
pub struct Target<'a> {
    pub folder: i64,
    pub name: Option<&'a str>,
    pub is_overwrite: bool,
}

pub async fn touch(tx: &mut Tx, ctx: &Ctx<'_>, ids: &[i64], mtime: i64) -> Result<Vec<Entry>> {
    let owners = owners(tx, ids).await?;
    let c = tx.conn().await?;
    for id in ids {
        let [held] = load(c, ctx, &owners, [*id]).await?;
        held.require(Permissions::UPDATE)?;
        let folder = held.live_parent()?;
        require_free(c, ctx, &[Spot::Node(*id)]).await?;
        sqlx::query(TOUCH)
            .bind(id)
            .bind(mtime)
            .execute(&mut *c)
            .await?;
        bump(c, folder, 0).await?;
    }
    find(c, ctx, Which::Ids(ids)).await
}

pub async fn set_my_stars(tx: &mut Tx, ctx: &Ctx<'_>, ids: &[i64], is_starred: bool) -> Result<()> {
    let person = ctx.require_person()?;
    let c = tx.conn().await?;
    if !is_starred {
        sqlx::query(UNSTAR)
            .bind(person)
            .bind(ids)
            .execute(c)
            .await?;
        return Ok(());
    }
    let seen: Vec<i64> = sqlx::query_scalar(STAR)
        .bind(person)
        .bind(ids)
        .bind(unix_now())
        .fetch_one(c)
        .await?;
    if ids.iter().all(|id| seen.contains(id)) {
        Ok(())
    } else {
        Err(Error::NotFound)
    }
}

async fn child(c: &mut PgConnection, folder: i64, name: &str) -> Result<Option<Node>> {
    Ok(sqlx::query_as(CHILD.as_str())
        .bind(folder)
        .bind(name)
        .fetch_optional(c)
        .await?)
}

pub(crate) async fn first_free(
    c: &mut PgConnection,
    folder: i64,
    wanted: Vec<String>,
) -> Result<String> {
    let taken: Vec<String> = sqlx::query_scalar(TAKEN_NAMES)
        .bind(folder)
        .bind(&wanted)
        .fetch_all(c)
        .await?;
    let free = wanted.iter().find(|name| !taken.contains(name)).cloned();
    free.ok_or_else(|| Error::AlreadyExists(wanted.into_iter().next().unwrap_or_default()))
}

fn mime_for(name: &str) -> String {
    mime_guess::from_path(name)
        .first_or_octet_stream()
        .to_string()
}
