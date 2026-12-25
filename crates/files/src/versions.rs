use acloud_base::secret::unix_now;
use acloud_base::{Ctx, Result, Tx};
use sqlx::PgConnection;

use crate::seen::{readable, require_reading};
use crate::{Entry, unmoved};

const OF_NODE: &str = include_str!("../sql/versions/of_node.sql");
const BY_IDS: &str = include_str!("../sql/versions/by_ids.sql");

#[derive(Clone, Copy, Debug)]
pub enum Of<'a> {
    Ids(&'a [i64]),
    Node(i64),
}

#[derive(sqlx::FromRow)]
struct Held {
    #[sqlx(flatten)]
    version: Version,
    held: i32,
}

#[derive(Clone, Debug, PartialEq, Eq, sqlx::FromRow)]
pub struct Version {
    pub id: i64,
    pub node_id: i64,
    pub blob: String,
    pub size: i64,
    pub mtime: i64,
}

pub async fn list(c: &mut PgConnection, ctx: &Ctx<'_>, of: Of<'_>) -> Result<Vec<Version>> {
    match of {
        Of::Node(node) => {
            readable(c, ctx, node).await?;
            Ok(sqlx::query_as(OF_NODE).bind(node).fetch_all(c).await?)
        }
        Of::Ids(ids) => {
            let found: Vec<Held> = sqlx::query_as(BY_IDS)
                .bind(ids)
                .bind(ctx.require_person()?)
                .bind(unix_now())
                .fetch_all(&mut *c)
                .await?;
            let bits: Vec<i32> = found.iter().map(|one| one.held).collect();
            require_reading(c, ctx, &bits).await?;
            Ok(found.into_iter().map(|one| one.version).collect())
        }
    }
}

pub async fn restore(tx: &mut Tx, ctx: &Ctx<'_>, id: i64) -> Result<Entry> {
    unmoved((tx, ctx, id))
}
