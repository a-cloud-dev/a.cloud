use std::collections::HashMap;

use acloud_base::secret::unix_now;
use acloud_base::{Ctx, Error, Result, Tx};
use sqlx::PgConnection;

use super::{Clash, child, first_free};
use crate::held::{bump, hold};
use crate::history::record;
use crate::limits::{require_depth, require_nodes};
use crate::locks::{Spot, require_free};
use crate::names::{numbered, validate_name};
use crate::{Entry, Permissions, Which, find};

const INSERT_DIR: &str = include_str!("../../sql/write/insert_dir.sql");
const DIR_MIME: &str = "httpd/unix-directory";

pub async fn create_folders(
    tx: &mut Tx,
    ctx: &Ctx<'_>,
    below: i64,
    paths: &[Vec<String>],
    clash: Clash,
) -> Result<Vec<Entry>> {
    let top = hold(tx, ctx, below).await?;
    top.require(Permissions::CREATE)?;
    top.require_live_folder()?;
    let c = tx.conn().await?;
    let mut made: Vec<i64> = Vec::with_capacity(paths.len());
    for path in paths {
        let (last, parents) = path.split_last().ok_or_else(no_name)?;
        let mut folder = below;
        for name in parents {
            folder = open_folder(c, ctx, (top.node.owner_id, folder), name, Clash::Reuse).await?;
        }
        made.push(open_folder(c, ctx, (top.node.owner_id, folder), last, clash).await?);
    }
    let found: HashMap<i64, Entry> = find(c, ctx, Which::Ids(&made))
        .await?
        .into_iter()
        .map(|entry| (entry.node.id, entry))
        .collect();
    made.iter()
        .map(|id| found.get(id).cloned().ok_or(Error::NotFound))
        .collect()
}

fn no_name() -> Error {
    Error::invalid("name", "use 1 to 250 bytes")
}

async fn open_folder(
    c: &mut PgConnection,
    ctx: &Ctx<'_>,
    (owner, parent): (i64, i64),
    name: &str,
    clash: Clash,
) -> Result<i64> {
    let person = ctx.require_person()?;
    let name = validate_name(name)?;
    let name = match clash {
        Clash::Rename => first_free(c, parent, numbered(&name, false)).await?,
        Clash::Refuse | Clash::Reuse => match child(c, parent, &name).await? {
            Some(old) if old.is_dir && matches!(clash, Clash::Reuse) => return Ok(old.id),
            Some(_) => return Err(Error::AlreadyExists(name)),
            None => name,
        },
    };
    require_free(c, ctx, &[Spot::NewIn(parent)]).await?;
    require_depth(c, parent, 0).await?;
    require_nodes(c, owner, 1).await?;
    let id: i64 = sqlx::query_scalar(INSERT_DIR)
        .bind(owner)
        .bind(parent)
        .bind(name)
        .bind(DIR_MIME)
        .bind(unix_now())
        .bind(person)
        .fetch_one(&mut *c)
        .await?;
    bump(c, parent, 0).await?;
    record(c, id, person, "created", None).await?;
    Ok(id)
}
