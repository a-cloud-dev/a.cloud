use acloud_base::secret::unix_now;
use acloud_base::{Actor, Ctx, Error, Lens, Result, only};
use sqlx::PgConnection;

use crate::{Entry, Node, Permissions};

const SEEN: &str = "SELECT owner_id, name,
        CASE WHEN owns($1, id, owner_id) THEN 31 ELSE share_bits($1, id, $3) END AS held
    FROM nodes WHERE id = $2";

const ALL_SEEN: &str = "SELECT NOT EXISTS (
        SELECT 1 FROM unnest($2::bigint[]) AS asked(id)
        WHERE NOT EXISTS (
            SELECT 1 FROM nodes n
            WHERE n.id = asked.id AND (n.owner_id = $1 OR share_bits($1, n.id, $3) <> 0)
                AND NOT ((SELECT receives_files($1)) AND waits_for($1, n.id))
        )
    )";

#[derive(sqlx::FromRow)]
pub(crate) struct Seen {
    pub owner_id: i64,
    pub name: String,
    held: i32,
}

pub(crate) async fn reachable(c: &mut PgConnection, me: i64, node: i64) -> Result<Seen> {
    let seen: Seen = sqlx::query_as(SEEN)
        .bind(me)
        .bind(node)
        .bind(unix_now())
        .fetch_one(&mut *c)
        .await?;
    if seen.held == 0 {
        return Err(Error::NotFound);
    }
    Ok(seen)
}

pub(crate) async fn require_reachable(c: &mut PgConnection, me: i64, nodes: &[i64]) -> Result<()> {
    let are_seen: bool = sqlx::query_scalar(ALL_SEEN)
        .bind(me)
        .bind(nodes)
        .bind(unix_now())
        .fetch_one(c)
        .await?;
    if are_seen {
        Ok(())
    } else {
        Err(Error::NotFound)
    }
}

pub(crate) async fn readable(c: &mut PgConnection, ctx: &Ctx<'_>, node: i64) -> Result<Seen> {
    let seen = reachable(c, ctx.require_person()?, node).await?;
    require_reading(c, ctx, &[seen.held]).await?;
    Ok(seen)
}

pub(crate) async fn require_reading(
    c: &mut PgConnection,
    ctx: &Ctx<'_>,
    held: &[i32],
) -> Result<()> {
    for lens in ctx.gate.lenses(c, &[ctx.actor]).await? {
        for bits in held {
            Permissions::from_bits(lens.left_of(*bits)).require(Permissions::READ)?;
        }
    }
    Ok(())
}

pub(crate) async fn readers(
    c: &mut PgConnection,
    ctx: &Ctx<'_>,
    near: &[(i64, i32)],
) -> Result<Vec<i64>> {
    let actors: Vec<Actor> = near.iter().map(|(id, _)| Actor::Person(*id)).collect();
    let lenses = ctx.gate.lenses(c, &actors).await?;
    Ok(near
        .iter()
        .zip(lenses)
        .filter(|((_, held), lens)| {
            Permissions::from_bits(lens.left_of(*held)).allows(Permissions::READ)
        })
        .map(|((person, _), _)| *person)
        .collect())
}

pub(crate) async fn lensed(
    c: &mut PgConnection,
    ctx: &Ctx<'_>,
    entries: Vec<Entry>,
) -> Result<Vec<Entry>> {
    if entries.is_empty() {
        return Ok(entries);
    }
    let lens = only(ctx.gate.lenses(c, &[ctx.actor]).await?)?;
    Ok(entries
        .into_iter()
        .map(|entry| through(&lens, entry))
        .collect())
}

fn through(lens: &Lens, entry: Entry) -> Entry {
    let permissions = Permissions::from_bits(lens.left_of(entry.permissions.bits()));
    if permissions.allows(Permissions::READ) {
        return Entry {
            permissions,
            ..entry
        };
    }
    Entry {
        node: Node {
            blob: None,
            checksum: None,
            ..entry.node
        },
        permissions,
        has_preview: false,
        ..entry
    }
}
