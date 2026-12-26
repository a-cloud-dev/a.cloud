use acloud_base::{Ctx, Result, Tx};
use sqlx::PgConnection;

use crate::unmoved;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Previews {
    pub small: Vec<u8>,
    pub large: Vec<u8>,
}

#[derive(Clone, Copy, Debug)]
pub enum Size {
    Small,
    Large,
}

pub async fn show(
    c: &mut PgConnection,
    ctx: &Ctx<'_>,
    node: i64,
    size: Size,
) -> Result<Option<Vec<u8>>> {
    unmoved((c, ctx, node, size))
}

pub async fn keep(
    tx: &mut Tx,
    ctx: &Ctx<'_>,
    node: i64,
    etag: &str,
    previews: &Previews,
) -> Result<()> {
    unmoved((tx, ctx, node, etag, previews))
}
