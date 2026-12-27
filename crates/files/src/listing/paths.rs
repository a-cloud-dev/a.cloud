use std::collections::HashMap;

use acloud_base::secret::unix_now;
use acloud_base::{Actor, Ctx, Result};
use sqlx::PgConnection;

use super::rows::mounts;
use crate::Crumb;
use crate::sql::query;

query!(PATHS, "listing/paths.sql");
query!(LINK_PATHS, "listing/link_paths.sql");

#[derive(sqlx::FromRow)]
pub(super) struct Step {
    pub(super) node_id: i64,
    pub(super) id: i64,
    pub(super) name: String,
    is_dir: bool,
    pub(super) is_top: bool,
    pub(super) is_team: bool,
    pub(super) is_trashed: bool,
    pub(super) home: Option<i64>,
}

pub async fn paths(
    c: &mut PgConnection,
    ctx: &Ctx<'_>,
    ids: &[i64],
) -> Result<HashMap<i64, Vec<Crumb>>> {
    let (me, steps) = steps(c, ctx, ids, false).await?;
    let trails = steps
        .chunk_by(|left, right| left.node_id == right.node_id)
        .map(upward);
    if matches!(ctx.actor, Actor::Link(_)) {
        return Ok(trails.filter_map(below_link).collect());
    }
    let trails: Vec<&[Step]> = trails.collect();
    let names = mount_names(c, me, &trails).await?;
    Ok(trails
        .into_iter()
        .filter_map(|trail| from_home(trail, &names))
        .collect())
}

pub(super) async fn steps(
    c: &mut PgConnection,
    ctx: &Ctx<'_>,
    ids: &[i64],
    is_checked: bool,
) -> Result<(i64, Vec<Step>)> {
    let (me, query) = match ctx.actor {
        Actor::Link(link) => (link, &LINK_PATHS),
        _ => (ctx.require_person()?, &PATHS),
    };
    let mut asked = sqlx::query_as(query.as_str())
        .bind(me)
        .bind(unix_now())
        .bind(ids);
    if !matches!(ctx.actor, Actor::Link(_)) {
        asked = asked.bind(is_checked);
    }
    let steps = asked.fetch_all(c).await?;
    Ok((me, steps))
}

pub(super) async fn mount_names(
    c: &mut PgConnection,
    me: i64,
    trails: &[&[Step]],
) -> Result<HashMap<i64, String>> {
    let is_mounted = |trail: &&[Step]| trail.last().is_some_and(|step| step.is_top);
    if !trails.iter().any(is_mounted) {
        return Ok(HashMap::new());
    }
    let mounted = mounts(c, me).await?;
    Ok(mounted
        .into_iter()
        .map(|mount| (mount.node.id, mount.name))
        .collect())
}

pub(super) fn upward(steps: &[Step]) -> &[Step] {
    let top = steps.iter().position(|step| step.is_top);
    top.and_then(|top| steps.get(..=top)).unwrap_or(steps)
}

fn downward(trail: &[Step]) -> Vec<Crumb> {
    trail
        .iter()
        .rev()
        .map(|step| Crumb {
            id: step.id,
            name: step.name.clone(),
            is_dir: step.is_dir,
            is_team: step.is_team,
        })
        .collect()
}

fn below_link(trail: &[Step]) -> Option<(i64, Vec<Crumb>)> {
    let top = trail.last().filter(|step| step.is_top)?;
    Some((top.node_id, downward(trail)))
}

fn from_home(trail: &[Step], names: &HashMap<i64, String>) -> Option<(i64, Vec<Crumb>)> {
    let top = trail.last()?;
    let mut crumbs = downward(trail);
    if top.is_top {
        names
            .get(&top.id)?
            .clone_into(&mut crumbs.first_mut()?.name);
        crumbs.insert(
            0,
            Crumb {
                id: top.home?,
                name: String::new(),
                is_dir: true,
                is_team: false,
            },
        );
    }
    Some((top.node_id, crumbs))
}
