use acloud_api as api;
use acloud_base::Result;
use acloud_core::Cloud;
use acloud_files::{Crumb, paths};

use super::drive;

fn place(trail: &[Crumb], is_mine: bool) -> Option<api::FilePlace> {
    let (itself, above) = trail.split_last()?;
    let parent = above.last().filter(|_| !itself.is_team)?;
    let (kind, id) = match (parent.is_team, above.len()) {
        (true, _) => (api::PlaceKind::Team, Some(parent.id)),
        (false, 1) if is_mine => (api::PlaceKind::Root, None),
        (false, 1) => (api::PlaceKind::Shared, None),
        (false, _) => (api::PlaceKind::Folder, Some(parent.id)),
    };
    Some(api::FilePlace {
        kind,
        id,
        name: id.map_or_else(String::new, |_| parent.name.clone()),
    })
}

async fn try_fill(cloud: &Cloud, user_id: i64, entries: &mut [api::FileEntry]) -> Result<()> {
    let ids: Vec<i64> = entries.iter().map(|entry| entry.id).collect();
    let mut c = cloud.base.connection().await?;
    let trails = paths(&mut c, &drive::person(cloud, user_id), &ids).await?;
    for entry in entries {
        let is_mine = entry.owner.id == user_id;
        entry.place = trails
            .get(&entry.id)
            .and_then(|trail| place(trail, is_mine));
    }
    Ok(())
}

pub async fn fill(cloud: &Cloud, user_id: i64, entries: &mut [api::FileEntry]) {
    if let Err(error) = try_fill(cloud, user_id, entries).await {
        tracing::warn!(%error, "the places of files could not be read");
    }
}
