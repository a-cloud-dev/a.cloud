use std::cmp::Reverse;
use std::collections::HashSet;

use acloud_base::{Ask, Ctx, Result};
use sqlx::PgConnection;

use crate::{Entry, Of, Person, View, Which, find, list, whole};

const RECENT: u16 = 40;
const MOST_FILES: usize = 12;
const MOST_FOLDERS: usize = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reason {
    ModifiedByMe,
    ModifiedByOther,
    CreatedByMe,
    SharedWithMe,
}

#[derive(Clone, Debug)]
pub struct Suggestion {
    pub entry: Entry,
    pub reason: Reason,
    pub by: Option<Person>,
}

#[derive(Clone, Debug)]
pub struct Suggestions {
    pub folders: Vec<Entry>,
    pub files: Vec<Suggestion>,
}

pub async fn suggestions(c: &mut PgConnection, ctx: &Ctx<'_>) -> Result<Suggestions> {
    let me = ctx.require_person()?;
    let ask = Ask::first(RECENT);
    let recent = list(c, ctx, Of::Recent, &View::default(), &ask).await?;
    let recent = recent.items;
    let shared = whole(c, ctx, Of::Shared).await?;
    let folders = folders_in_use(c, ctx, &recent).await?;
    Ok(Suggestions {
        folders,
        files: files(me, recent, shared),
    })
}

async fn folders_in_use(
    c: &mut PgConnection,
    ctx: &Ctx<'_>,
    recent: &[Entry],
) -> Result<Vec<Entry>> {
    let mut seen = HashSet::new();
    let parents: Vec<i64> = recent
        .iter()
        .filter_map(|entry| entry.node.parent_id)
        .filter(|id| seen.insert(*id))
        .take(MOST_FOLDERS + 1)
        .collect();
    let mut found = find(c, ctx, Which::Ids(&parents)).await?;
    found.retain(|folder| folder.node.parent_id.is_some() && folder.node.is_dir);
    found.truncate(MOST_FOLDERS);
    Ok(found)
}

fn files(me: i64, recent: Vec<Entry>, shared: Vec<Entry>) -> Vec<Suggestion> {
    let mut seen = HashSet::new();
    let given = shared.into_iter().filter(|entry| !entry.node.is_dir);
    let mut all: Vec<Suggestion> = recent
        .into_iter()
        .map(|entry| changed(me, entry))
        .chain(given.map(handed))
        .filter(|one| seen.insert(one.entry.node.id))
        .collect();
    all.sort_by_key(|one| Reverse(one.entry.node.mtime));
    all.truncate(MOST_FILES);
    all
}

fn changed(me: i64, entry: Entry) -> Suggestion {
    let node = &entry.node;
    let (reason, by) = match &entry.modified_by {
        Some(person) if person.id != me => (Reason::ModifiedByOther, Some(person.clone())),
        _ if entry.owner.id != me => (Reason::ModifiedByOther, None),
        _ if node.created_at == node.mtime => (Reason::CreatedByMe, None),
        _ => (Reason::ModifiedByMe, None),
    };
    Suggestion { entry, reason, by }
}

fn handed(entry: Entry) -> Suggestion {
    let by = Some(entry.owner.clone());
    Suggestion {
        entry,
        reason: Reason::SharedWithMe,
        by,
    }
}
