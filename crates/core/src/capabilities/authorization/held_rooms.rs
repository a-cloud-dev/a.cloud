use super::Resources;
use std::collections::BTreeSet;

use super::others::Watcher;
use super::rooms::{AskedRoom, FILE, RoomRights, rights_in};
use crate::capabilities::CapabilityResult;
use crate::identity::{SessionKey, sessions_standing};
use crate::plugins::page_versions;
use acloud_base::transactions::begin_snapshot;
use acloud_rights::Entries;
use acloud_rights::zones::{Origin, files_decision};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeldRoom {
    pub kind: String,
    pub id: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeldStream {
    pub scope: String,
    pub tenant: String,
    pub plugin: String,
    pub user: i64,
    pub session: SessionKey,
    pub origin: Origin,
    pub rooms: Vec<HeldRoom>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoomStanding {
    pub version: String,
    pub rights: RoomRights,
}

pub type StreamStanding = Vec<Option<RoomStanding>>;

struct Open<'a> {
    place: usize,
    stream: &'a HeldStream,
    digest: &'a str,
}

impl Open<'_> {
    fn asked(&self) -> impl Iterator<Item = AskedRoom<'_>> {
        self.stream.rooms.iter().map(|room| AskedRoom {
            watcher: Watcher {
                tenant: &self.stream.tenant,
                plugin: &self.stream.plugin,
                user: self.stream.user,
            },
            digest: self.digest,
            kind: &room.kind,
            id: &room.id,
        })
    }

    fn page(&self) -> (&str, &str) {
        (&self.stream.plugin, self.digest)
    }
}

impl Resources {
    pub async fn streams_standing(
        &self,
        held: &[HeldStream],
    ) -> CapabilityResult<Vec<Option<StreamStanding>>> {
        let mut state = begin_snapshot(&self.db).await?;
        let people: BTreeSet<i64> = held.iter().map(|stream| stream.user).collect();
        let entries = Entries::load(&mut state, people.into_iter().collect()).await?;
        let keys: Vec<&SessionKey> = held.iter().map(|stream| &stream.session).collect();
        let sessions = sessions_standing(&mut state, &keys).await?;
        let open: Vec<Open<'_>> = held
            .iter()
            .enumerate()
            .filter(|(_, stream)| sessions.contains(&(stream.user, stream.session)))
            .filter_map(|(place, stream)| {
                let zone = stream.origin.trust(entries.zones()).zone_id;
                let digest = entries.enter(&stream.scope, &zone, (stream.user, &stream.plugin))?;
                Some(Open {
                    place,
                    stream,
                    digest,
                })
            })
            .collect();
        let pages: BTreeSet<(&str, &str)> = open.iter().map(Open::page).collect();
        let versions = page_versions(&mut state, &pages.into_iter().collect::<Vec<_>>()).await?;
        let asked: Vec<AskedRoom<'_>> = open.iter().flat_map(Open::asked).collect();
        let mut rights = rights_in(&mut state, &asked).await?.into_iter();
        state.commit().await?;
        let mut standing = vec![None; held.len()];
        for one in &open {
            let page = (one.stream.plugin.clone(), one.digest.to_owned());
            let version = versions.get(&page);
            let trust = one.stream.origin.trust(entries.zones());
            let are_files_closed = files_decision(entries.zones(), &trust)
                .restriction()
                .is_some();
            let rooms = rights.by_ref().take(one.stream.rooms.len());
            let rooms = rooms.zip(&one.stream.rooms).map(|(rights, room)| {
                let rights = if are_files_closed && room.kind == FILE {
                    RoomRights::default()
                } else {
                    rights
                };
                let version = version.filter(|_| rights.read)?.clone();
                Some(RoomStanding { version, rights })
            });
            standing[one.place] = Some(rooms.collect());
        }
        Ok(standing)
    }
}
