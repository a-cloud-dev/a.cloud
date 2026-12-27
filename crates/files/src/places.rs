use std::collections::HashMap;

use acloud_base::{Ctx, Result};
use sqlx::PgConnection;

use crate::{Crumb, paths};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Place {
    Root,
    Shared,
    Team { id: i64, name: String },
    Folder { id: i64, name: String },
}

#[derive(Clone, Copy, Debug)]
pub struct Placed {
    pub id: i64,
    pub owner_id: i64,
}

pub async fn places(
    c: &mut PgConnection,
    ctx: &Ctx<'_>,
    of: &[Placed],
) -> Result<HashMap<i64, Place>> {
    let me = ctx.require_person()?;
    let ids: Vec<i64> = of.iter().map(|one| one.id).collect();
    let trails = paths(c, ctx, &ids).await?;
    Ok(of
        .iter()
        .filter_map(|one| {
            let place = place(trails.get(&one.id)?, one.owner_id == me)?;
            Some((one.id, place))
        })
        .collect())
}

fn place(trail: &[Crumb], is_mine: bool) -> Option<Place> {
    let (itself, above) = trail.split_last()?;
    let parent = above.last().filter(|_| !itself.is_team)?;
    let (id, name) = (parent.id, parent.name.clone());
    Some(match (parent.is_team, above.len()) {
        (true, _) => Place::Team { id, name },
        (false, 1) if is_mine => Place::Root,
        (false, 1) => Place::Shared,
        (false, _) => Place::Folder { id, name },
    })
}
