use acloud_api as api;
use acloud_base::Result;
use acloud_core::Cloud;
use acloud_files::places::{Place, Placed, places};

use super::drive;

fn view(place: Place) -> api::FilePlace {
    let (kind, id, name) = match place {
        Place::Root => (api::PlaceKind::Root, None, String::new()),
        Place::Shared => (api::PlaceKind::Shared, None, String::new()),
        Place::Team { id, name } => (api::PlaceKind::Team, Some(id), name),
        Place::Folder { id, name } => (api::PlaceKind::Folder, Some(id), name),
    };
    api::FilePlace { kind, id, name }
}

async fn try_fill(cloud: &Cloud, user_id: i64, entries: &mut [api::FileEntry]) -> Result<()> {
    let placed: Vec<Placed> = entries
        .iter()
        .map(|entry| Placed {
            id: entry.id,
            owner_id: entry.owner.id,
        })
        .collect();
    let mut c = cloud.base.connection().await?;
    let found = places(&mut c, &drive::person(cloud, user_id), &placed).await?;
    for entry in entries {
        entry.place = found.get(&entry.id).cloned().map(view);
    }
    Ok(())
}

pub async fn fill(cloud: &Cloud, user_id: i64, entries: &mut [api::FileEntry]) {
    if let Err(error) = try_fill(cloud, user_id, entries).await {
        tracing::warn!(%error, "the places of files could not be read");
    }
}
