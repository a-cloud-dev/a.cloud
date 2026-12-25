use std::collections::HashMap;

use acloud_base::{Ask, Ctx, Page, Result};
use sqlx::PgConnection;

use crate::{Crumb, Entry, unmoved};

#[derive(Clone, Copy, Debug)]
pub enum Which<'a> {
    Ids(&'a [i64]),
    Path(&'a [String]),
}

#[derive(Clone, Copy, Debug)]
pub enum Of<'a> {
    Folder(i64),
    Recent,
    Starred,
    Shared,
    Trashed,
    Matching(&'a Search<'a>),
}

#[derive(Clone, Copy, Debug)]
pub struct Search<'a> {
    pub text: &'a str,
    pub within: Within,
    pub is_dir: Option<bool>,
    pub types: &'a [String],
}

#[derive(Clone, Copy, Debug)]
pub enum Within {
    Everything,
    Own,
    Shared,
    Folder(i64),
}

#[derive(Clone, Debug, Default)]
pub struct View {
    pub sort: Option<By>,
    pub is_descending: bool,
    pub kind: Option<Kind>,
    pub owner: Option<i64>,
    pub modified: Option<Age>,
}

#[derive(Clone, Copy, Debug)]
pub enum By {
    Id,
    Name,
    Modified,
    Size,
}

#[derive(Clone, Copy, Debug)]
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Counts {
    pub folders: i64,
    pub files: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Usage {
    pub used: i64,
    pub trashed: i64,
    pub versions: i64,
    pub quota: Option<i64>,
}

pub async fn find(c: &mut PgConnection, ctx: &Ctx<'_>, which: Which<'_>) -> Result<Vec<Entry>> {
    unmoved((c, ctx, which))
}

pub async fn list(
    c: &mut PgConnection,
    ctx: &Ctx<'_>,
    of: Of<'_>,
    view: &View,
    ask: &Ask,
) -> Result<Page<Entry>> {
    unmoved((c, ctx, of, view, ask))
}

pub async fn paths(
    c: &mut PgConnection,
    ctx: &Ctx<'_>,
    ids: &[i64],
) -> Result<HashMap<i64, Vec<Crumb>>> {
    unmoved((c, ctx, ids))
}

pub async fn counts(
    c: &mut PgConnection,
    ctx: &Ctx<'_>,
    folders: &[i64],
) -> Result<HashMap<i64, Counts>> {
    unmoved((c, ctx, folders))
}

pub async fn readers(
    c: &mut PgConnection,
    ctx: &Ctx<'_>,
    id: i64,
    among: &[i64],
) -> Result<Vec<i64>> {
    unmoved((c, ctx, id, among))
}

pub async fn room(c: &mut PgConnection, ctx: &Ctx<'_>, folder: i64) -> Result<Option<i64>> {
    unmoved((c, ctx, folder))
}

pub async fn usage(c: &mut PgConnection, people: &[i64]) -> Result<HashMap<i64, Usage>> {
    unmoved((c, people))
}
