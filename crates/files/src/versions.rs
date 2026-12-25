use acloud_base::{Ctx, Result, Tx};
use sqlx::PgConnection;

use crate::{Entry, unmoved};

#[derive(Clone, Copy, Debug)]
pub enum Of<'a> {
    Ids(&'a [i64]),
    Node(i64),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Version {
    pub id: i64,
    pub node_id: i64,
    pub blob: String,
    pub size: i64,
    pub mtime: i64,
}

pub async fn list(c: &mut PgConnection, ctx: &Ctx<'_>, of: Of<'_>) -> Result<Vec<Version>> {
    unmoved((c, ctx, of))
}

pub async fn restore(tx: &mut Tx, ctx: &Ctx<'_>, id: i64) -> Result<Entry> {
    unmoved((tx, ctx, id))
}
