use acloud_base::secret::unix_now;
use acloud_base::{Actor, Ctx, Error, Result};
use sqlx::PgConnection;

use crate::Permissions;

const SEEN: &str = "SELECT owner_id, name,
        CASE WHEN owner_id = $1 THEN 31 ELSE share_bits($1, id, $3) END AS held
    FROM nodes WHERE id = $2";

#[derive(sqlx::FromRow)]
pub(crate) struct Seen {
    pub owner_id: i64,
    pub name: String,
    held: i32,
}

pub(crate) async fn readable(c: &mut PgConnection, ctx: &Ctx<'_>, node: i64) -> Result<Seen> {
    let seen: Seen = sqlx::query_as(SEEN)
        .bind(ctx.require_person()?)
        .bind(node)
        .bind(unix_now())
        .fetch_one(&mut *c)
        .await?;
    if seen.held == 0 {
        return Err(Error::NotFound);
    }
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
