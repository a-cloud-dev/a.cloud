use super::others::Watcher;
use super::{Resource, unavailable};
use crate::capabilities::{Capabilities, CapabilityError, CapabilityResult};
use crate::iam::plugin::{PluginRules, declared_kinds};

const FILE: &str = "file";

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct RoomRights {
    pub read: bool,
    pub write: bool,
}

impl Capabilities {
    pub async fn room_rights(
        &self,
        watcher: Watcher<'_>,
        digest: &str,
        (kind, id): (&str, &str),
    ) -> CapabilityResult<RoomRights> {
        if kind == FILE {
            return self.file_room_rights(watcher, id).await;
        }
        let live = declared_kinds(&self.db, watcher.plugin, digest)
            .await?
            .into_iter()
            .find(|found| found.kind == kind)
            .and_then(|found| found.live);
        let Some(live) = live else {
            return Ok(RoomRights::default());
        };
        let resource = Resource {
            owner: watcher.plugin.to_owned(),
            kind: kind.to_owned(),
            id: id.to_owned(),
        };
        let rules = PluginRules::load(&self.db).await.map_err(unavailable)?;
        let found = self
            .people_on(watcher.tenant, &resource, &[watcher.user], None)
            .await?;
        let may = |action: &str| {
            found
                .iter()
                .any(|person| person.may(&rules, &resource, action))
        };
        let write = may(&live.write);
        Ok(RoomRights {
            read: write || may(&live.read),
            write,
        })
    }

    async fn file_room_rights(
        &self,
        watcher: Watcher<'_>,
        id: &str,
    ) -> CapabilityResult<RoomRights> {
        let Ok(node) = id.parse() else {
            return Ok(RoomRights::default());
        };
        let holder = (watcher.tenant, watcher.plugin);
        match self.access_of(holder, Some(watcher.user), node).await {
            Ok(access) => Ok(RoomRights {
                read: true,
                write: access.is_writable(),
            }),
            Err(CapabilityError::NotFound | CapabilityError::Denied) => Ok(RoomRights::default()),
            Err(error) => Err(error),
        }
    }
}
