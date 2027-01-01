use std::collections::{HashMap, HashSet};

use acloud_base::secret::unix_now;
use acloud_base::{Ctx, Error, Result, Tx};
use sqlx::PgConnection;

use super::{Relocation, TRANSFER_COUNTS, Target, Written, child, mime_for};
use crate::held::{Held, bump, load, owners};
use crate::history::record;
use crate::limits::{depth_of, require_bytes, require_nodes, require_tree_depth, tree_size};
use crate::locks::{Spot, require_free};
use crate::names::validate_name;
use crate::properties::MAX_BYTES_PER_PERSON;
use crate::trash::move_to_trash;
use crate::{Entry, Node, Permissions, Which, find};

const IS_WITHIN: &str = include_str!("../../sql/write/is_within.sql");
const CHANGE_OWNER: &str = include_str!("../../sql/write/change_owner.sql");
const MOVE_NODE: &str = include_str!("../../sql/write/move_node.sql");
const COPY_TREE: &str = include_str!("../../sql/write/copy_tree.sql");
const MAX_COPIED: i64 = 50_000;

struct Step {
    source: Held,
    folder: Held,
    name: String,
    old: Option<Node>,
}

pub async fn relocate(
    tx: &mut Tx,
    ctx: &Ctx<'_>,
    ids: &[i64],
    target: &Target<'_>,
    how: Relocation,
) -> Result<Vec<Written>> {
    if target.name.is_some() && ids.len() > 1 {
        return Err(Error::invalid("name", "several items keep their names"));
    }
    let mut seen = HashSet::new();
    let sources: Vec<i64> = ids.iter().copied().filter(|id| seen.insert(*id)).collect();
    let involved: Vec<i64> = sources.iter().copied().chain([target.folder]).collect();
    let owners = owners(tx, &involved).await?;
    let c = tx.conn().await?;
    let mut done: Vec<(i64, bool)> = Vec::with_capacity(sources.len());
    for id in sources {
        let [source, folder] = load(c, ctx, &owners, [id, target.folder]).await?;
        let step = prepared(c, source, folder, target).await?;
        done.push(match how {
            Relocation::Move => moved(c, ctx, &step, target).await?,
            Relocation::Copy => copied(c, ctx, &step, target).await?,
        });
    }
    let ids: Vec<i64> = done.iter().map(|(id, _)| *id).collect();
    let mut entries: HashMap<i64, Entry> = find(c, ctx, Which::Ids(&ids))
        .await?
        .into_iter()
        .map(|entry| (entry.node.id, entry))
        .collect();
    done.into_iter()
        .map(|(id, is_created)| {
            let entry = entries.remove(&id).ok_or(Error::NotFound)?;
            Ok(Written { entry, is_created })
        })
        .collect()
}

async fn prepared(
    c: &mut PgConnection,
    source: Held,
    folder: Held,
    target: &Target<'_>,
) -> Result<Step> {
    source.require(Permissions::READ)?;
    if !source.is_reachable {
        return Err(Error::NotFound);
    }
    if source.node.parent_id.is_none() {
        return Err(Error::Forbidden);
    }
    folder.require(Permissions::READ)?;
    folder.require_live_folder()?;
    if is_within(c, folder.node.id, source.node.id).await? {
        return Err(Error::invalid("target", "a folder cannot go into itself"));
    }
    let name = match target.name {
        Some(name) => validate_name(name)?,
        None => source.node.name.clone(),
    };
    Ok(Step {
        old: child(c, folder.node.id, &name).await?,
        source,
        folder,
        name,
    })
}

async fn moved(
    c: &mut PgConnection,
    ctx: &Ctx<'_>,
    step: &Step,
    target: &Target<'_>,
) -> Result<(i64, bool)> {
    let person = ctx.require_person()?;
    let source = &step.source.node;
    if step.source.is_mount {
        return Err(Error::Forbidden);
    }
    require_spots(c, ctx, Some(Spot::Tree(source.id)), step, target).await?;
    let is_rename = source.parent_id == Some(target.folder);
    if is_rename && source.name == step.name {
        return Ok((source.id, false));
    }
    require_right(c, step, is_rename).await?;
    if takes_from_another(step, person) {
        return taken(c, step, target, person).await;
    }
    clear(c, step, target).await?;
    if step.source.home != step.folder.home {
        change_owner(c, source, step.folder.node.owner_id).await?;
    }
    let mime = if source.is_dir {
        source.mime.clone()
    } else {
        mime_for(&step.name)
    };
    sqlx::query(MOVE_NODE)
        .bind(source.id)
        .bind(target.folder)
        .bind(&step.name)
        .bind(mime)
        .bind(person)
        .execute(&mut *c)
        .await?;
    if is_rename {
        bump(c, target.folder, 0).await?;
    } else {
        bump(c, step.source.live_parent()?, -source.size).await?;
        bump(c, target.folder, source.size).await?;
    }
    let kind = if is_rename { "renamed" } else { "moved" };
    record(c, source.id, person, kind, Some(&step.name)).await?;
    Ok((source.id, step.old.is_none()))
}

async fn require_right(c: &mut PgConnection, step: &Step, is_rename: bool) -> Result<()> {
    if is_rename {
        return step.source.require(Permissions::UPDATE);
    }
    step.source.require(Permissions::DELETE)?;
    step.folder.require(Permissions::CREATE)?;
    require_place(c, step).await
}

fn takes_from_another(step: &Step, person: i64) -> bool {
    let home = step.source.home;
    home != person && home != step.folder.home
}

async fn taken(
    c: &mut PgConnection,
    step: &Step,
    target: &Target<'_>,
    person: i64,
) -> Result<(i64, bool)> {
    let source = &step.source.node;
    require_copyable(c, source).await?;
    let done = duplicated(c, step, target, person).await?;
    move_to_trash(c, source).await?;
    record(c, source.id, person, "trashed", None).await?;
    Ok(done)
}

async fn copied(
    c: &mut PgConnection,
    ctx: &Ctx<'_>,
    step: &Step,
    target: &Target<'_>,
) -> Result<(i64, bool)> {
    let person = ctx.require_person()?;
    let source = &step.source.node;
    let owner = step.folder.node.owner_id;
    step.folder.require(Permissions::CREATE)?;
    if step.old.as_ref().is_some_and(|old| old.id == source.id) {
        return Err(Error::invalid(
            "target",
            "the source and the target are the same",
        ));
    }
    let count = require_copyable(c, source).await?;
    require_nodes(c, owner, count).await?;
    if source.is_dir {
        require_tree_depth(c, target.folder, source.id).await?;
    }
    require_bytes(c, owner, source.size).await?;
    require_spots(c, ctx, None, step, target).await?;
    duplicated(c, step, target, person).await
}

async fn require_copyable(c: &mut PgConnection, source: &Node) -> Result<i64> {
    let count = tree_size(c, source.id, MAX_COPIED + 1).await?;
    if count > MAX_COPIED {
        return Err(Error::invalid("source", "too many items to copy at once"));
    }
    Ok(count)
}

async fn duplicated(
    c: &mut PgConnection,
    step: &Step,
    target: &Target<'_>,
    person: i64,
) -> Result<(i64, bool)> {
    let source = &step.source.node;
    clear(c, step, target).await?;
    let id: i64 = sqlx::query_scalar(COPY_TREE)
        .bind(source.id)
        .bind(step.folder.node.owner_id)
        .bind(target.folder)
        .bind(&step.name)
        .bind(mime_for(&step.name))
        .bind(unix_now())
        .bind(person)
        .bind(MAX_BYTES_PER_PERSON)
        .fetch_one(&mut *c)
        .await?;
    bump(c, target.folder, source.size).await?;
    record(c, id, person, "created", None).await?;
    Ok((id, step.old.is_none()))
}

async fn is_within(c: &mut PgConnection, node: i64, ancestor: i64) -> Result<bool> {
    Ok(sqlx::query_scalar(IS_WITHIN)
        .bind(node)
        .bind(ancestor)
        .fetch_one(c)
        .await?)
}

async fn require_spots(
    c: &mut PgConnection,
    ctx: &Ctx<'_>,
    source: Option<Spot>,
    step: &Step,
    target: &Target<'_>,
) -> Result<()> {
    let old = step.old.as_ref().filter(|_| target.is_overwrite);
    let spots: Vec<Spot> = source
        .into_iter()
        .chain([Spot::NewIn(target.folder)])
        .chain(old.map(|old| Spot::Tree(old.id)))
        .collect();
    require_free(c, ctx, &spots).await
}

async fn require_place(c: &mut PgConnection, step: &Step) -> Result<()> {
    let (source, folder) = (&step.source.node, &step.folder.node);
    if source.is_dir && depth_of(c, folder.id).await? + 1 > depth_of(c, source.id).await? {
        require_tree_depth(c, folder.id, source.id).await?;
    }
    if step.source.home != step.folder.home {
        require_bytes(c, folder.owner_id, source.size).await?;
        let count = tree_size(c, source.id, i64::MAX).await?;
        require_nodes(c, folder.owner_id, count).await?;
    }
    Ok(())
}

async fn clear(c: &mut PgConnection, step: &Step, target: &Target<'_>) -> Result<()> {
    let Some(old) = &step.old else {
        return Ok(());
    };
    if !target.is_overwrite {
        return Err(Error::AlreadyExists(step.name.clone()));
    }
    step.folder.require(Permissions::DELETE)?;
    if is_within(c, step.source.node.id, old.id).await? {
        return Err(Error::invalid("target", "the target contains the source"));
    }
    move_to_trash(c, old).await
}

async fn change_owner(c: &mut PgConnection, source: &Node, owner: i64) -> Result<()> {
    if source.owner_id == owner {
        return Ok(());
    }
    let (nodes, version_bytes, _): (i64, i64, i64) = sqlx::query_as(CHANGE_OWNER)
        .bind(source.id)
        .bind(owner)
        .bind(source.owner_id)
        .fetch_one(&mut *c)
        .await?;
    sqlx::query(TRANSFER_COUNTS)
        .bind(owner)
        .bind(source.owner_id)
        .bind(nodes)
        .bind(version_bytes)
        .execute(c)
        .await?;
    Ok(())
}
