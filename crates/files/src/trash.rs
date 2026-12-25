use acloud_base::{Ctx, Result, Tx};

use crate::{Entry, unmoved};

#[derive(Clone, Copy, Debug)]
pub enum Bin<'a> {
    Ids(&'a [i64]),
    Whole,
}

pub async fn trash(tx: &mut Tx, ctx: &Ctx<'_>, ids: &[i64]) -> Result<()> {
    unmoved((tx, ctx, ids))
}

pub async fn restore(tx: &mut Tx, ctx: &Ctx<'_>, ids: &[i64]) -> Result<Vec<Entry>> {
    unmoved((tx, ctx, ids))
}

pub async fn purge(tx: &mut Tx, ctx: &Ctx<'_>, bin: Bin<'_>) -> Result<()> {
    unmoved((tx, ctx, bin))
}
