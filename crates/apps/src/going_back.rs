use std::collections::{BTreeMap, BTreeSet};

use acloud_rights::Refusals;
use sqlx::PgConnection;

use super::door::Entered;
use super::error::ComponentError;
use super::reach::{Release, last_active, releases_of, require_no_wider_release};
use super::resolve::{ArtifactRef, BoundEdge, Graph};
use super::subscriptions::{ComponentSubscription, change_on, subscriptions};

type Active = BTreeMap<String, Release>;

pub(super) async fn require_known_switch(
    c: &mut PgConnection,
    scope: &str,
    (before, after): (Option<&Graph>, &Graph),
    refused: &Refusals,
    entered: &Entered<'_>,
) -> Result<(), ComponentError> {
    let apps: Vec<&str> = after.order.iter().map(|one| one.plugin.as_str()).collect();
    let active = last_active(c, scope, &apps).await?;
    let is_moved = |member: &&ArtifactRef| {
        active.get(&member.plugin).map(|one| &one.digest) != Some(&member.digest)
    };
    let moved: Vec<ArtifactRef> = after.order.iter().filter(is_moved).cloned().collect();
    if moved.is_empty() {
        return Ok(());
    }
    let heard = silence_refused(c, scope, (&moved, refused), entered).await?;
    if entered.allows_new() {
        return Ok(());
    }
    require_known_manifests(c, (&moved, &active), entered).await?;
    require_known_edges((before, after), &moved, entered)?;
    require_known_events(c, scope, (&heard, &active), entered).await
}

async fn silence_refused(
    c: &mut PgConnection,
    scope: &str,
    (moved, refused): (&[ArtifactRef], &Refusals),
    entered: &Entered<'_>,
) -> Result<Vec<ComponentSubscription>, ComponentError> {
    let mut heard = Vec::new();
    for mut one in subscriptions(c, scope, moved).await? {
        if !one.approved {
            continue;
        }
        if refused.event(&one.consumer, &one.source, &one.name) {
            one.approved = false;
            change_on(c, scope, &one, entered.by).await?;
        } else {
            heard.push(one);
        }
    }
    Ok(heard)
}

async fn require_known_manifests(
    c: &mut PgConnection,
    (moved, active): (&[ArtifactRef], &Active),
    entered: &Entered<'_>,
) -> Result<(), ComponentError> {
    let (apps, digests): (Vec<&str>, Vec<&str>) = moved
        .iter()
        .map(|one| (one.plugin.as_str(), one.digest.as_str()))
        .unzip();
    for release in releases_of(c, (&apps, &digests)).await? {
        require_no_wider_release(&release, active.get(&release.plugin_id), entered)?;
    }
    Ok(())
}

fn require_known_edges(
    (before, after): (Option<&Graph>, &Graph),
    moved: &[ArtifactRef],
    entered: &Entered<'_>,
) -> Result<(), ComponentError> {
    let known = before.into_iter().flat_map(|graph| &graph.edges);
    let known: BTreeSet<_> = known.map(wire).collect();
    let is_moved = |app: &str| moved.iter().any(|one| one.plugin == app);
    let mut edges = after.edges.iter();
    let new = edges.find(|edge| {
        !known.contains(&wire(edge)) && (is_moved(&edge.consumer) || is_moved(&edge.provider))
    });
    new.map_or(Ok(()), |edge| {
        entered.require_approval(|| wire(edge).1.to_owned())
    })
}

fn wire(edge: &BoundEdge) -> (&str, &str, &str) {
    let name = edge.interface.split('@').next().unwrap_or_default();
    (&edge.consumer, name, &edge.provider)
}

async fn require_known_events(
    c: &mut PgConnection,
    scope: &str,
    (heard, active): (&[ComponentSubscription], &Active),
    entered: &Entered<'_>,
) -> Result<(), ComponentError> {
    let running: Vec<ArtifactRef> = active
        .values()
        .map(|one| ArtifactRef::new(one.plugin_id.clone(), one.digest.clone()))
        .collect();
    let known = subscriptions(c, scope, &running).await?;
    let is_known = |one: &ComponentSubscription| {
        known.iter().any(|other| {
            other.approved
                && (&other.consumer, &other.source, &other.name)
                    == (&one.consumer, &one.source, &one.name)
        })
    };
    let new = heard.iter().find(|one| !is_known(one));
    new.map_or(Ok(()), |one| entered.require_approval(|| one.name.clone()))
}
