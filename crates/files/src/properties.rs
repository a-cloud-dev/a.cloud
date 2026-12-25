use std::collections::HashMap;

use acloud_base::{Ctx, Result, Tx};
use sqlx::PgConnection;

use crate::unmoved;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Property {
    pub namespace: String,
    pub name: String,
    pub value: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Change {
    Set(Property),
    Remove { namespace: String, name: String },
}

pub async fn list(
    c: &mut PgConnection,
    ctx: &Ctx<'_>,
    nodes: &[i64],
) -> Result<HashMap<i64, Vec<Property>>> {
    unmoved((c, ctx, nodes))
}

pub async fn change(tx: &mut Tx, ctx: &Ctx<'_>, node: i64, changes: &[Change]) -> Result<()> {
    unmoved((tx, ctx, node, changes))
}
