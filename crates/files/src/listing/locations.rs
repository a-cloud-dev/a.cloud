use std::collections::HashMap;

use acloud_base::{Ctx, Result};
use sqlx::PgConnection;

use super::paths::{Step, mount_names, steps, upward};
use crate::{Permissions, Which, find};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Top {
    Own,
    Shared,
    Team,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Location {
    pub id: i64,
    pub top: Top,
    pub folders: Vec<String>,
}

pub async fn locations(c: &mut PgConnection, ctx: &Ctx<'_>, ids: &[i64]) -> Result<Vec<Location>> {
    ctx.require_person()?;
    let readable: Vec<i64> = find(c, ctx, Which::Ids(ids))
        .await?
        .into_iter()
        .filter(|entry| entry.permissions.allows(Permissions::READ))
        .map(|entry| entry.node.id)
        .collect();
    let (me, steps) = steps(c, ctx, &readable, true).await?;
    let trails: Vec<&[Step]> = steps
        .chunk_by(|left, right| left.node_id == right.node_id)
        .filter(|trail| !trail.iter().any(|step| step.is_trashed))
        .map(upward)
        .collect();
    let names = mount_names(c, me, &trails).await?;
    let mut found: HashMap<i64, Location> = trails
        .into_iter()
        .filter_map(|trail| location(trail, &names))
        .map(|location| (location.id, location))
        .collect();
    Ok(ids.iter().filter_map(|id| found.remove(id)).collect())
}

fn location(trail: &[Step], names: &HashMap<i64, String>) -> Option<Location> {
    let (itself, top) = (trail.first()?, trail.last()?);
    let is_home_tree = Some(top.id) == top.home;
    if !top.is_top && !is_home_tree {
        return None;
    }
    let shown = if top.is_top {
        trail
    } else {
        &trail[..trail.len() - 1]
    };
    let mut folders: Vec<String> = shown
        .iter()
        .skip(1)
        .rev()
        .map(|step| step.name.clone())
        .collect();
    if top.is_top && trail.len() > 1 {
        names.get(&top.id)?.clone_into(folders.first_mut()?);
    }
    let kind = match (trail.iter().any(|step| step.is_team), top.is_top) {
        (true, _) => Top::Team,
        (false, true) => Top::Shared,
        (false, false) => Top::Own,
    };
    Some(Location {
        id: itself.node_id,
        top: kind,
        folders,
    })
}
