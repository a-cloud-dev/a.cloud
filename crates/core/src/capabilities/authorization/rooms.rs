use super::Resources;
use crate::capabilities::drive::files_open_from;
use std::collections::{BTreeSet, HashMap};

use sqlx::PgConnection;

use super::guards::{RoomGuard, RoomKey, RoomRight, guards_of};
use super::others::{Claim, Person, Watcher, people_claiming};
use super::{Resource, unavailable};
use crate::capabilities::CapabilityResult;
use crate::capabilities::drive::{Asked, Cover, covers};
use crate::iam::plugin::{KindsOf, LiveRights, PluginKind, PluginRules, kinds_of};

pub(super) const FILE: &str = "file";

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct RoomRights {
    pub read: bool,
    pub write: bool,
}

pub(super) struct AskedRoom<'a> {
    pub(super) watcher: Watcher<'a>,
    pub(super) digest: &'a str,
    pub(super) kind: &'a str,
    pub(super) id: &'a str,
}

enum Way {
    Closed,
    File(i64),
    Shares { read: String, write: String },
    Guarded,
}

impl<'a> AskedRoom<'a> {
    const fn key(&self) -> RoomKey<'a> {
        (self.watcher.tenant, self.watcher.plugin, self.kind, self.id)
    }

    fn resource(&self, kind: &str, id: &str) -> Resource {
        Resource {
            owner: self.watcher.plugin.to_owned(),
            kind: kind.to_owned(),
            id: id.to_owned(),
        }
    }

    const fn claim(&self, kind: &'a str, id: &'a str) -> Claim<'a> {
        Claim {
            tenant: self.watcher.tenant,
            plugin: self.watcher.plugin,
            kind,
            id,
            person: self.watcher.user,
        }
    }
}

struct Evidence<'a> {
    rules: PluginRules,
    guards: &'a HashMap<RoomKey<'a>, RoomGuard>,
    declared: &'a KindsOf,
    people: HashMap<Claim<'a>, Person>,
}

impl Evidence<'_> {
    fn declared_kind(&self, room: &AskedRoom<'_>, kind: &str) -> Option<&PluginKind> {
        let of = (room.watcher.plugin.to_owned(), room.digest.to_owned());
        let all = self.declared.get(&of)?;
        all.iter().find(|one| one.kind == kind)
    }

    fn may(&self, room: &AskedRoom<'_>, (kind, id): (&str, &str), action: &str) -> bool {
        let Some(found) = self.declared_kind(room, kind) else {
            return false;
        };
        let resource = room.resource(kind, id);
        self.people
            .get(&room.claim(kind, id))
            .is_some_and(|person| person.may(&self.rules, &resource, found.shows(), action))
    }

    fn is_kept_out(&self, room: &AskedRoom<'_>) -> bool {
        let found = self.declared_kind(room, room.kind);
        let Some(sees) = found.and_then(|found| found.sees.as_deref()) else {
            return false;
        };
        let resource = room.resource(room.kind, room.id);
        self.people
            .get(&room.claim(room.kind, room.id))
            .is_some_and(|person| person.is_kept_out(&self.rules, &resource, sees))
    }

    fn holds_all(&self, room: &AskedRoom<'_>, lists: &[Vec<RoomRight>]) -> bool {
        lists.iter().all(|choices| {
            choices
                .iter()
                .any(|right| self.may(room, (&right.kind, &right.id), &right.action))
        })
    }

    fn guarded(&self, room: &AskedRoom<'_>) -> RoomRights {
        let Some(guard) = self.guards.get(&room.key()) else {
            return RoomRights::default();
        };
        if self.is_kept_out(room) {
            return RoomRights::default();
        }
        let read = self.holds_all(room, &guard.read);
        RoomRights {
            read,
            write: read && self.holds_all(room, &guard.write),
        }
    }

    fn shared(&self, room: &AskedRoom<'_>, (read, write): (&str, &str)) -> RoomRights {
        let place = (room.kind, room.id);
        let read = self.may(room, place, read);
        RoomRights {
            read,
            write: read && self.may(room, place, write),
        }
    }
}

async fn ways(
    conn: &mut PgConnection,
    asked: &[AskedRoom<'_>],
) -> CapabilityResult<(Vec<Way>, KindsOf)> {
    let declaring: BTreeSet<(&str, &str)> = asked
        .iter()
        .filter(|room| room.kind != FILE)
        .map(|room| (room.watcher.plugin, room.digest))
        .collect();
    let declared = if declaring.is_empty() {
        HashMap::new()
    } else {
        kinds_of(conn, &declaring.into_iter().collect::<Vec<_>>()).await?
    };
    let ways = asked
        .iter()
        .map(|room| {
            if room.kind == FILE {
                return room.id.parse().map_or(Way::Closed, Way::File);
            }
            let of = (room.watcher.plugin.to_owned(), room.digest.to_owned());
            let kinds = declared.get(&of).into_iter().flatten();
            let live = kinds
                .filter(|found| found.kind == room.kind)
                .find_map(|found| found.live.clone());
            match live {
                None => Way::Closed,
                Some(LiveRights::Word(_)) => Way::Guarded,
                Some(LiveRights::Shares { read, write }) => Way::Shares { read, write },
            }
        })
        .collect();
    Ok((ways, declared))
}

fn claims_of<'a>(
    asked: &[AskedRoom<'a>],
    ways: &[Way],
    guards: &'a HashMap<RoomKey<'a>, RoomGuard>,
) -> Vec<Claim<'a>> {
    let mut claims = Vec::new();
    for (room, way) in asked.iter().zip(ways) {
        match way {
            Way::Closed | Way::File(_) => {}
            Way::Shares { .. } => claims.push(room.claim(room.kind, room.id)),
            Way::Guarded => {
                claims.push(room.claim(room.kind, room.id));
                let rights = guards
                    .get(&room.key())
                    .into_iter()
                    .flat_map(RoomGuard::rights);
                claims.extend(rights.map(|right| room.claim(&right.kind, &right.id)));
            }
        }
    }
    claims
}

async fn files_of(
    conn: &mut PgConnection,
    asked: &[AskedRoom<'_>],
    ways: &[Way],
) -> CapabilityResult<HashMap<usize, Cover>> {
    let mut places = Vec::new();
    let mut files = Vec::new();
    for (place, (room, way)) in asked.iter().zip(ways).enumerate() {
        if let Way::File(node) = way {
            places.push(place);
            files.push(Asked {
                tenant: room.watcher.tenant,
                plugin: room.watcher.plugin,
                acting: Some(room.watcher.user),
                node: *node,
            });
        }
    }
    let covers = covers(conn, &files).await?;
    Ok(places
        .into_iter()
        .zip(covers)
        .filter_map(|(place, cover)| Some((place, cover?)))
        .collect())
}

pub(super) async fn rights_in(
    conn: &mut PgConnection,
    asked: &[AskedRoom<'_>],
) -> CapabilityResult<Vec<RoomRights>> {
    let (ways, declared) = ways(conn, asked).await?;
    let guarded: Vec<RoomKey<'_>> = asked
        .iter()
        .zip(&ways)
        .filter(|(_, way)| matches!(way, Way::Guarded))
        .map(|(room, _)| room.key())
        .collect();
    let guards = guards_of(conn, &guarded).await?;
    let claims = claims_of(asked, &ways, &guards);
    let found = people_claiming(conn, &claims).await?;
    let claimed = |place: i64| claims.get(usize::try_from(place - 1).ok()?).cloned();
    let evidence = Evidence {
        rules: PluginRules::load(&mut *conn).await.map_err(unavailable)?,
        guards: &guards,
        declared: &declared,
        people: found
            .into_iter()
            .filter_map(|person| Some((claimed(person.place)?, person)))
            .collect(),
    };
    let files = files_of(conn, asked, &ways).await?;
    let rights = |(place, (room, way)): (usize, (&AskedRoom<'_>, &Way))| match way {
        Way::Closed => RoomRights::default(),
        Way::Guarded => evidence.guarded(room),
        Way::Shares { read, write } => evidence.shared(room, (read, write)),
        Way::File(_) => files
            .get(&place)
            .map_or_else(RoomRights::default, |cover| RoomRights {
                read: true,
                write: cover.is_writable(),
            }),
    };
    Ok(asked.iter().zip(&ways).enumerate().map(rights).collect())
}

impl Resources {
    pub async fn room_rights_from(
        &self,
        zone: &str,
        watcher: Watcher<'_>,
        digest: &str,
        (kind, id): (&str, &str),
    ) -> CapabilityResult<RoomRights> {
        if kind == FILE && !files_open_from(&mut *self.db.acquire().await?, zone).await? {
            return Ok(RoomRights::default());
        }
        self.room_rights(watcher, digest, (kind, id)).await
    }

    pub async fn room_rights(
        &self,
        watcher: Watcher<'_>,
        digest: &str,
        (kind, id): (&str, &str),
    ) -> CapabilityResult<RoomRights> {
        let asked = AskedRoom {
            watcher,
            digest,
            kind,
            id,
        };
        let mut connection = self.db.acquire().await?;
        let rights = rights_in(&mut connection, &[asked]).await?;
        Ok(rights.into_iter().next().unwrap_or_default())
    }
}
