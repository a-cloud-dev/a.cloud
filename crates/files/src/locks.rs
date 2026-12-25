use acloud_base::{Ctx, Result, Tx};
use sqlx::PgConnection;

use crate::unmoved;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Lock {
    pub node_id: i64,
    pub owner_id: i64,
    pub token: String,
    pub is_exclusive: bool,
    pub is_infinite: bool,
    pub owner_info: String,
    pub timeout: i64,
    pub expires_at: i64,
}

#[derive(Clone, Copy, Debug)]
pub struct NewLock<'a> {
    pub node_id: i64,
    pub is_exclusive: bool,
    pub is_infinite: bool,
    pub owner_info: &'a str,
    pub timeout: i64,
}

pub async fn list(c: &mut PgConnection, ctx: &Ctx<'_>, nodes: &[i64]) -> Result<Vec<Lock>> {
    unmoved((c, ctx, nodes))
}

pub async fn require_free(c: &mut PgConnection, ctx: &Ctx<'_>, nodes: &[i64]) -> Result<()> {
    unmoved((c, ctx, nodes))
}

pub async fn lock(tx: &mut Tx, ctx: &Ctx<'_>, new: &NewLock<'_>) -> Result<Lock> {
    unmoved((tx, ctx, new))
}

pub async fn refresh(tx: &mut Tx, ctx: &Ctx<'_>, node: i64, timeout: i64) -> Result<Option<Lock>> {
    unmoved((tx, ctx, node, timeout))
}

pub async fn unlock(tx: &mut Tx, ctx: &Ctx<'_>, node: i64, token: Option<&str>) -> Result<bool> {
    unmoved((tx, ctx, node, token))
}

pub async fn sweep(tx: &mut Tx) -> Result<u64> {
    unmoved(tx)
}
