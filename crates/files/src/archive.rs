use std::collections::HashSet;

use acloud_base::{Ctx, Error, Result};
use sqlx::PgConnection;

use crate::{Entry, Of, Which, find, whole};

pub const MAX_CHOSEN: usize = 5_000;
const MAX_ENTRIES: usize = 100_000;
const MAX_PATH_BYTES: usize = 8 * 1024 * 1024;

const LEFT_OUT: &str = "Not included.txt";

#[derive(Debug)]
pub struct Member {
    pub id: i64,
    pub path: String,
    pub is_dir: bool,
}

#[derive(Debug, Default)]
pub struct Plan {
    pub members: Vec<Member>,
    pub left_out: Vec<String>,
    pub note: String,
    path_bytes: usize,
}

impl Plan {
    fn makes_room_for(&mut self, path: &str) -> Result<()> {
        self.path_bytes += path.len();
        if self.path_bytes > MAX_PATH_BYTES {
            return Err(too_much());
        }
        Ok(())
    }
}

fn too_much() -> Error {
    Error::invalid("ids", "too much to download at once")
}

pub async fn plan(c: &mut PgConnection, ctx: &Ctx<'_>, ids: &[i64]) -> Result<Plan> {
    let mut plan = Plan::default();
    let mut taken = HashSet::new();
    let mut seen = HashSet::new();
    let ids: Vec<i64> = ids.iter().copied().filter(|id| seen.insert(*id)).collect();
    let chosen = find(c, ctx, Which::Ids(&ids)).await?;
    if chosen.len() < ids.len() {
        return Err(Error::NotFound);
    }
    for entry in chosen {
        let top = unique(&mut taken, &entry.name);
        collect(c, ctx, entry, top, &mut plan).await?;
    }

    if !plan.left_out.is_empty() && plan.members.iter().all(|member| member.is_dir) {
        return Err(Error::Forbidden);
    }
    plan.note = unique(&mut taken, LEFT_OUT);

    Ok(plan)
}

fn unique(taken: &mut HashSet<String>, name: &str) -> String {
    let mut candidate = name.to_owned();
    let mut counter = 1;
    while !taken.insert(candidate.clone()) {
        counter += 1;
        candidate = format!("{name} ({counter})");
    }

    candidate
}

async fn collect(
    c: &mut PgConnection,
    ctx: &Ctx<'_>,
    root: Entry,
    path: String,
    plan: &mut Plan,
) -> Result<()> {
    plan.makes_room_for(&path)?;
    let mut pending = vec![(root, path)];
    while let Some((entry, path)) = pending.pop() {
        let is_left_out = !entry.node.is_dir && entry.node.content().is_err();
        let visited = plan.members.len() + plan.left_out.len();
        if visited >= MAX_ENTRIES {
            return Err(too_much());
        }
        if is_left_out {
            plan.left_out.push(path);
            continue;
        }
        plan.members.push(Member {
            id: entry.node.id,
            path: path.clone(),
            is_dir: entry.node.is_dir,
        });
        if entry.node.is_dir {
            for child in whole(c, ctx, Of::Folder(entry.node.id)).await? {
                let child_path = format!("{path}/{}", child.name);
                plan.makes_room_for(&child_path)?;
                pending.push((child, child_path));
            }
        }
    }

    Ok(())
}
