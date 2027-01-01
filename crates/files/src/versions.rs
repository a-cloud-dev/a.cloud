use acloud_base::secret::unix_now;
use acloud_base::{Ctx, Error, Result, Tx, only};
use sqlx::PgConnection;

use crate::held::{bump, load};
use crate::locks::{Spot, require_free};
use crate::seen::{readable, require_reading};
use crate::{Entry, Permissions, Which, find};

const OF_NODE: &str = include_str!("../sql/versions/of_node.sql");
const BY_IDS: &str = include_str!("../sql/versions/by_ids.sql");
const TAKE: &str = include_str!("../sql/versions/take_version.sql");
const PUSH_CURRENT: &str = include_str!("../sql/versions/push_current_version.sql");
const SWAP_CONTENT: &str = include_str!("../sql/versions/swap_content.sql");
const NODE: &str = "SELECT node_id FROM versions WHERE id = $1";
const OWNERS: &str = "SELECT DISTINCT held_with(n.owner_id)
    FROM versions v JOIN nodes n ON n.id = v.node_id WHERE v.id = ANY($1)";
pub(crate) const MAX_VERSIONS: i64 = 20;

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

#[derive(sqlx::FromRow)]
struct Taken {
    #[sqlx(flatten)]
    version: Version,
    checksum: Option<String>,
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
    let person = ctx.require_person()?;
    let owners = tx.hold_found(OWNERS, &[id]).await?;
    let c = tx.conn().await?;
    let node: i64 = sqlx::query_scalar(NODE).bind(id).fetch_one(&mut *c).await?;
    let [held] = load(c, ctx, &owners, [node]).await?;
    held.require(Permissions::UPDATE)?;
    let folder = held.live_parent()?;
    require_free(c, ctx, &[Spot::Node(node)]).await?;
    let taken: Option<Taken> = sqlx::query_as(TAKE)
        .bind(id)
        .bind(node)
        .fetch_optional(&mut *c)
        .await?;
    let Taken { version, checksum } = taken.ok_or(Error::Changed)?;
    sqlx::query(PUSH_CURRENT)
        .bind(node)
        .bind(&version.blob)
        .bind(MAX_VERSIONS)
        .execute(&mut *c)
        .await?;
    sqlx::query(SWAP_CONTENT)
        .bind(node)
        .bind(&version.blob)
        .bind(version.size)
        .bind(version.mtime)
        .bind(checksum)
        .bind(person)
        .execute(&mut *c)
        .await?;
    bump(c, folder, version.size - held.node.size).await?;
    only(find(c, ctx, Which::Ids(&[node])).await?)
}
