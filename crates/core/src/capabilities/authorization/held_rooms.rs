use std::collections::BTreeSet;

use super::others::Watcher;
use super::rooms::{AskedRoom, RoomRights, rights_in};
use crate::capabilities::{Capabilities, CapabilityResult};
use crate::plugins::{Entries, page_versions};
use crate::transactions::begin_snapshot;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeldRoom {
    pub scope: String,
    pub zone: String,
    pub tenant: String,
    pub plugin: String,
    pub user: i64,
    pub kind: String,
    pub id: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoomStanding {
    pub version: String,
    pub rights: RoomRights,
}

impl HeldRoom {
    fn watcher(&self) -> Watcher<'_> {
        Watcher {
            tenant: &self.tenant,
            plugin: &self.plugin,
            user: self.user,
        }
    }
}

impl Capabilities {
    pub async fn rooms_standing(
        &self,
        held: &[HeldRoom],
    ) -> CapabilityResult<Vec<Option<RoomStanding>>> {
        let mut state = begin_snapshot(&self.db).await?;
        let people: BTreeSet<i64> = held.iter().map(|room| room.user).collect();
        let entries = Entries::load(&mut state, people.into_iter().collect()).await?;
        let open: Vec<(usize, &HeldRoom, &str)> = held
            .iter()
            .enumerate()
            .filter_map(|(place, room)| {
                let digest = entries.enter(&room.scope, &room.zone, (room.user, &room.plugin))?;
                Some((place, room, digest))
            })
            .collect();
        let pages: BTreeSet<(&str, &str)> = open
            .iter()
            .map(|(_, room, digest)| (room.plugin.as_str(), *digest))
            .collect();
        let versions = page_versions(&mut state, &pages.into_iter().collect::<Vec<_>>()).await?;
        let asked: Vec<AskedRoom<'_>> = open
            .iter()
            .map(|(_, room, digest)| AskedRoom {
                watcher: room.watcher(),
                digest,
                kind: &room.kind,
                id: &room.id,
            })
            .collect();
        let rights = rights_in(&mut state, &asked).await?;
        state.commit().await?;
        let mut standing = vec![None; held.len()];
        for ((place, room, digest), rights) in open.iter().zip(rights) {
            let page = (room.plugin.clone(), (*digest).to_owned());
            standing[*place] = versions
                .get(&page)
                .map(|version| RoomStanding {
                    version: version.clone(),
                    rights,
                })
                .filter(|standing| standing.rights.read);
        }
        Ok(standing)
    }
}
