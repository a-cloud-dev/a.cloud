use std::collections::{HashMap, HashSet};

use acloud_base::{Ctx, Error, Result, Tx, only};
use sqlx::PgConnection;

use crate::{
    Entry, Of, Permissions, Relocation, Target, Which, find, paths, purge, relocate, restore,
    set_my_stars, trash, whole,
};

#[derive(Clone, Copy, Debug)]
pub enum Act {
    Star(bool),
    Trash,
    Restore,
    Purge,
    Relocate { folder: i64, how: Relocation },
}

#[derive(Clone, Copy, Debug)]
pub struct Chosen<'a> {
    pub act: Act,
    pub ids: &'a [i64],
    pub names: &'a [String],
}

#[derive(Debug)]
pub struct Step {
    pub id: i64,
    name: String,
    act: Act,
}

#[derive(Debug)]
pub struct Plan {
    pub steps: Vec<Step>,
    pub refused: Vec<(i64, Error)>,
}

pub async fn plan(c: &mut PgConnection, ctx: &Ctx<'_>, chosen: &Chosen<'_>) -> Result<Plan> {
    let folder = match chosen.act {
        Act::Relocate { folder, .. } => Some(only(find(c, ctx, Which::Ids(&[folder])).await?)?),
        _ => None,
    };
    let found = match chosen.act {
        Act::Restore | Act::Purge => whole(c, ctx, Of::Trashed).await?,
        _ => find(c, ctx, Which::Ids(chosen.ids)).await?,
    };
    let found: HashMap<i64, Entry> = found
        .into_iter()
        .map(|entry| (entry.node.id, entry))
        .collect();
    let mut plan = Plan {
        steps: Vec::with_capacity(chosen.ids.len()),
        refused: Vec::new(),
    };
    for (index, &id) in chosen.ids.iter().enumerate() {
        match checked(found.get(&id), chosen.act, folder.as_ref()) {
            Ok(entry) => plan.steps.push(Step {
                id,
                name: chosen.names.get(index).unwrap_or(&entry.name).clone(),
                act: chosen.act,
            }),
            Err(error) => plan.refused.push((id, error)),
        }
    }
    if plan.refused.is_empty() && takes_what_is_inside(chosen.act) {
        let inside = inside_others(c, ctx, chosen.ids).await?;
        plan.steps.retain(|step| !inside.contains(&step.id));
    }
    Ok(plan)
}

fn checked<'e>(entry: Option<&'e Entry>, act: Act, folder: Option<&Entry>) -> Result<&'e Entry> {
    let entry = entry.ok_or(Error::NotFound)?;
    if matches!(act, Act::Restore | Act::Purge) {
        return Ok(entry);
    }
    if entry.node.trashed_at.is_some() {
        return Err(Error::NotFound);
    }
    if is_allowed(entry, act, folder) {
        Ok(entry)
    } else {
        Err(Error::Forbidden)
    }
}

fn is_allowed(entry: &Entry, act: Act, folder: Option<&Entry>) -> bool {
    let takes_new = folder.is_none_or(|folder| folder.permissions.allows(Permissions::CREATE));
    let may_delete = entry.permissions.allows(Permissions::DELETE);
    match act {
        Act::Trash => entry.is_mount || may_delete,
        Act::Relocate {
            folder,
            how: Relocation::Move,
        } => {
            let stays = entry.node.parent_id == Some(folder);
            !entry.is_mount && (stays || may_delete && takes_new)
        }
        Act::Relocate {
            how: Relocation::Copy,
            ..
        } => takes_new,
        Act::Star(_) | Act::Restore | Act::Purge => true,
    }
}

const fn takes_what_is_inside(act: Act) -> bool {
    matches!(act, Act::Trash | Act::Purge | Act::Relocate { .. })
}

async fn inside_others(
    c: &mut PgConnection,
    ctx: &Ctx<'_>,
    chosen: &[i64],
) -> Result<HashSet<i64>> {
    let trails = paths(c, ctx, chosen).await?;
    let chosen: HashSet<i64> = chosen.iter().copied().collect();
    Ok(trails
        .into_iter()
        .filter(|(id, trail)| {
            let mut above = trail.iter().filter(|crumb| crumb.id != *id);
            above.any(|crumb| chosen.contains(&crumb.id))
        })
        .map(|(id, _)| id)
        .collect())
}

impl Step {
    pub async fn run(&self, tx: &mut Tx, ctx: &Ctx<'_>) -> Result<()> {
        let ids = [self.id];
        match self.act {
            Act::Star(is_starred) => set_my_stars(tx, ctx, &ids, is_starred).await,
            Act::Trash => trash(tx, ctx, &ids).await,
            Act::Restore => restore(tx, ctx, &ids).await.map(drop),
            Act::Purge => purge(tx, ctx, &ids).await,
            Act::Relocate { folder, how } => {
                let target = Target {
                    folder,
                    name: Some(&self.name),
                    is_overwrite: false,
                };
                relocate(tx, ctx, &ids, &target, how).await.map(drop)
            }
        }
    }
}
