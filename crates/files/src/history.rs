use acloud_base::{Ctx, Result, Tx};
use sqlx::PgConnection;

use crate::unmoved;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Activity {
    pub id: i64,
    pub actor_id: Option<i64>,
    pub actor: Option<String>,
    pub kind: String,
    pub detail: Option<String>,
    pub created_at: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Comment {
    pub id: i64,
    pub author_id: Option<i64>,
    pub author: Option<String>,
    pub body: String,
    pub created_at: i64,
    pub can_delete: bool,
}

pub async fn activity(c: &mut PgConnection, ctx: &Ctx<'_>, node: i64) -> Result<Vec<Activity>> {
    unmoved((c, ctx, node))
}

pub async fn comments(c: &mut PgConnection, ctx: &Ctx<'_>, node: i64) -> Result<Vec<Comment>> {
    unmoved((c, ctx, node))
}

pub async fn comment(tx: &mut Tx, ctx: &Ctx<'_>, node: i64, body: &str) -> Result<Comment> {
    unmoved((tx, ctx, node, body))
}

pub async fn delete_comment(tx: &mut Tx, ctx: &Ctx<'_>, node: i64, id: i64) -> Result<()> {
    unmoved((tx, ctx, node, id))
}
