use std::collections::HashMap;

use acloud_base::secret::unix_now;
use acloud_base::{Ask, Ctx, Error, Page, Result};
use sqlx::postgres::PgRow;
use sqlx::{FromRow, PgConnection, Row};

use crate::sql::query;
use crate::{Entry, seen};

mod find;
mod folder;
mod locations;
mod order;
mod paths;
mod rows;
mod whole;

pub use find::{Which, find};
pub use locations::{Location, Top, locations};
pub use paths::paths;

query!(COUNTS, "listing/counts.sql");
query!(READERS, "listing/readers.sql");
query!(ROOM, "listing/room.sql");
query!(USAGE, "listing/usage.sql");

const MAX_SELECTED: usize = 10_000;

#[derive(Clone, Copy, Debug)]
pub enum Of<'a> {
    Folder(i64),
    Recent,
    Starred,
    Shared,
    Trashed,
    Matching(&'a Search<'a>),
    Timeline(&'a Timeline<'a>),
}

#[derive(Clone, Copy, Debug)]
pub struct Timeline<'a> {
    pub types: &'a [String],
    pub spans: &'a [(i64, i64)],
    pub is_starred: bool,
    pub below: Option<i64>,
}

#[derive(Clone, Copy, Debug)]
pub struct Search<'a> {
    pub text: &'a str,
    pub within: Within<'a>,
    pub is_dir: Option<bool>,
    pub types: &'a [String],
}

#[derive(Clone, Copy, Debug)]
pub enum Within<'a> {
    Everything,
    Own,
    Shared,
    Folder(i64),
    Below(&'a [i64]),
}

#[derive(Clone, Debug, Default)]
pub struct View {
    pub sort: Option<By>,
    pub is_descending: bool,
    pub kind: Option<Kind>,
    pub owner: Option<i64>,
    pub modified: Option<Age>,
    pub name: Option<String>,
}

#[derive(Clone, Copy, Debug)]
pub enum By {
    Name,
    Modified,
    Size,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Folder,
    Document,
    Spreadsheet,
    Presentation,
    Pdf,
    Image,
    Video,
    Audio,
    Archive,
}

#[derive(Clone, Copy, Debug)]
pub enum Age {
    Today,
    Week,
    Month,
    Year,
}

impl View {
    const fn is_plain(&self) -> bool {
        matches!(
            self,
            Self {
                sort: None,
                is_descending: false,
                kind: None,
                owner: None,
                modified: None,
                name: None,
            }
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, sqlx::FromRow)]
pub struct Counts {
    pub folders: i64,
    pub files: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, sqlx::FromRow)]
pub struct Usage {
    pub used: i64,
    pub trashed: i64,
    pub versions: i64,
    pub quota: Option<i64>,
}

pub async fn list(
    c: &mut PgConnection,
    ctx: &Ctx<'_>,
    of: Of<'_>,
    view: &View,
    ask: &Ask,
) -> Result<Page<Entry>> {
    let page = match (ctx.actor.account(), of) {
        (Some(me), Of::Folder(id)) if view.is_plain() => folder::by_name(c, me, id, ask).await?,
        (Some(me), Of::Folder(id)) => folder::ordered(c, me, id, view, ask).await?,
        _ => whole::page(c, ctx, of, view, ask).await?,
    };
    Ok(Page {
        items: seen::lensed(c, ctx, page.items).await?,
        ..page
    })
}

pub async fn whole(c: &mut PgConnection, ctx: &Ctx<'_>, of: Of<'_>) -> Result<Vec<Entry>> {
    let found = whole::entries(c, ctx.actor, of, whole::MAX_FOUND).await?;
    seen::lensed(c, ctx, found).await
}

pub async fn select(
    c: &mut PgConnection,
    ctx: &Ctx<'_>,
    of: Of<'_>,
    view: &View,
) -> Result<Vec<i64>> {
    let items = match (ctx.actor.account(), of) {
        (Some(me), Of::Folder(id)) => folder::index(c, me, id).await?.0,
        _ => whole::entries(c, ctx.actor, of, whole::MAX_FOUND)
            .await?
            .iter()
            .map(order::Light::from)
            .collect(),
    };
    let kept = order::sorted(items, view);
    if kept.len() > MAX_SELECTED {
        return Err(Error::invalid(
            "query",
            "too many entries to select at once",
        ));
    }
    Ok(kept.into_iter().map(|item| item.id).collect())
}

pub async fn counts(
    c: &mut PgConnection,
    ctx: &Ctx<'_>,
    folders: &[i64],
) -> Result<HashMap<i64, Counts>> {
    counts_of(c, ctx.require_person()?, folders).await
}

async fn counts_of(c: &mut PgConnection, me: i64, folders: &[i64]) -> Result<HashMap<i64, Counts>> {
    let rows = sqlx::query(COUNTS.as_str())
        .bind(me)
        .bind(unix_now())
        .bind(folders)
        .fetch_all(c)
        .await?;
    by_id(&rows)
}

pub async fn readers(
    c: &mut PgConnection,
    ctx: &Ctx<'_>,
    id: i64,
    among: &[i64],
) -> Result<Vec<i64>> {
    let near: Vec<(i64, i32)> = sqlx::query_as(READERS.as_str())
        .bind(among)
        .bind(unix_now())
        .bind(id)
        .fetch_all(&mut *c)
        .await?;
    seen::readers(c, ctx, &near).await
}

pub async fn room(c: &mut PgConnection, ctx: &Ctx<'_>, folder: i64) -> Result<Option<i64>> {
    let (held, used, trashed, quota): (i32, i64, i64, Option<i64>) = sqlx::query_as(ROOM.as_str())
        .bind(ctx.require_person()?)
        .bind(unix_now())
        .bind(folder)
        .fetch_one(c)
        .await?;
    if held == 0 {
        return Err(Error::NotFound);
    }
    Ok(quota.map(|quota| (quota - used - trashed).max(0)))
}

pub async fn usage(c: &mut PgConnection, people: &[i64]) -> Result<HashMap<i64, Usage>> {
    let rows = sqlx::query(USAGE.as_str())
        .bind(people)
        .fetch_all(c)
        .await?;
    by_id(&rows)
}

fn by_id<'r, T: FromRow<'r, PgRow>>(rows: &'r [PgRow]) -> Result<HashMap<i64, T>> {
    rows.iter()
        .map(|row| Ok((row.try_get("id")?, T::from_row(row)?)))
        .collect()
}
