use acloud_base::{Ctx, Result, Tx};

use crate::blobs::StoredBlob;
use crate::{Entry, unmoved};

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

pub async fn put(tx: &mut Tx, ctx: &Ctx<'_>, put: &Put<'_>) -> Result<Written> {
    unmoved((tx, ctx, put))
}

pub async fn create_folders(
    tx: &mut Tx,
    ctx: &Ctx<'_>,
    below: i64,
    paths: &[Vec<String>],
    clash: Clash,
) -> Result<Vec<Entry>> {
    unmoved((tx, ctx, below, paths, clash))
}

pub async fn relocate(
    tx: &mut Tx,
    ctx: &Ctx<'_>,
    ids: &[i64],
    target: &Target<'_>,
    how: Relocation,
) -> Result<Vec<Written>> {
    unmoved((tx, ctx, ids, target, how))
}

pub async fn touch(tx: &mut Tx, ctx: &Ctx<'_>, ids: &[i64], mtime: i64) -> Result<Vec<Entry>> {
    unmoved((tx, ctx, ids, mtime))
}

pub async fn star(tx: &mut Tx, ctx: &Ctx<'_>, ids: &[i64], is_starred: bool) -> Result<()> {
    unmoved((tx, ctx, ids, is_starred))
}
