use std::collections::HashMap;

use acloud_base::{Ask, Ctx, Place, only};
use acloud_files::{self as files, Clash, Crumb, Entry, Of, View, Which};
use sqlx::PgConnection;

use crate::dav::error::DavError;
use crate::dav::state::Call;

const PAGE: u16 = 2000;

pub(crate) async fn entry_at(call: &Call, segments: &[String]) -> Result<Entry, DavError> {
    find(call, segments).await?.ok_or_else(DavError::not_found)
}

pub(crate) async fn find(call: &Call, segments: &[String]) -> Result<Option<Entry>, DavError> {
    let mut c = call.cloud().base.connection().await?;
    let found = files::find(&mut c, &call.ctx(), Which::Path(segments)).await?;
    Ok(found.into_iter().next())
}

pub(crate) async fn all(
    c: &mut PgConnection,
    ctx: &Ctx<'_>,
    of: Of<'_>,
) -> acloud_base::Result<Vec<Entry>> {
    let mut ask = Ask::first(PAGE);
    let mut found = Vec::new();
    loop {
        let page = files::list(c, ctx, of, &View::default(), &ask).await?;
        found.extend(page.items);
        let Some(next) = page.next else {
            return Ok(found);
        };
        ask.from = Place::After(next);
    }
}

fn directory(entry: Entry) -> Result<Entry, DavError> {
    if entry.node.is_dir {
        Ok(entry)
    } else {
        Err(DavError::conflict("Parent node is not a directory"))
    }
}

pub(crate) async fn parent_dir(call: &Call, segments: &[String]) -> Result<Entry, DavError> {
    let parent = find(call, segments).await?;
    directory(parent.ok_or_else(|| DavError::conflict("Parent node does not exist"))?)
}

pub(crate) async fn ensure_dirs(call: &Call, segments: &[String]) -> Result<Entry, DavError> {
    if let Some(found) = find(call, segments).await? {
        return directory(found);
    }
    let mut folder = entry_at(call, &[]).await?;
    let mut missing = segments;
    for end in 1..=segments.len() {
        let (known, rest) = segments.split_at(end);
        let Some(found) = find(call, known).await? else {
            break;
        };
        folder = directory(found)?;
        missing = rest;
    }
    if missing.is_empty() {
        return Ok(folder);
    }
    let mut tx = call.cloud().base.begin();
    let below = folder.node.id;
    let paths = [missing.to_vec()];
    let made = files::create_folders(&mut tx, &call.ctx(), below, &paths, Clash::Reuse).await?;
    tx.commit().await?;
    Ok(only(made)?)
}

pub(crate) fn split_name(segments: &[String]) -> Result<(&[String], &str), DavError> {
    segments
        .split_last()
        .map(|(name, parent)| (parent, name.as_str()))
        .ok_or_else(|| DavError::forbidden("The root folder cannot be changed"))
}

pub(crate) async fn trails(
    c: &mut PgConnection,
    ctx: &Ctx<'_>,
    entries: &[Entry],
) -> acloud_base::Result<HashMap<i64, Vec<Crumb>>> {
    let ids: Vec<i64> = entries.iter().map(|entry| entry.node.id).collect();
    files::paths(c, ctx, &ids).await
}

pub(crate) fn entry_path(trails: &HashMap<i64, Vec<Crumb>>, entry: &Entry) -> Vec<String> {
    trails
        .get(&entry.node.id)
        .into_iter()
        .flatten()
        .filter(|crumb| crumb.id != entry.node.id && !crumb.name.is_empty())
        .map(|crumb| crumb.name.clone())
        .chain([entry.name.clone()])
        .collect()
}
