use super::{LiveDocument, LiveRooms, Room};
use crate::capabilities::authorization::Watcher;
use crate::capabilities::{Capabilities, CapabilityError, CapabilityResult, Invocation, Principal};
use crate::events::EventBus;

enum Need {
    Read,
    Write,
}

fn failed(error: crate::Error) -> CapabilityError {
    match error {
        crate::Error::Invalid { field, reason } => {
            CapabilityError::Invalid(format!("{field}: {reason}"))
        }
        crate::Error::QuotaExceeded => CapabilityError::Limit("the storage is full".into()),
        error => {
            tracing::error!(%error, "a live document could not be reached");
            CapabilityError::Unavailable
        }
    }
}

impl Capabilities {
    async fn room_of(
        &self,
        invocation: &Invocation,
        kind: &str,
        id: &str,
        need: Need,
    ) -> CapabilityResult<(LiveRooms, Room, i64)> {
        let Principal::User(user) = &invocation.principal else {
            return Err(CapabilityError::Denied);
        };
        let watcher = Watcher {
            tenant: &invocation.tenant,
            plugin: &invocation.plugin,
            user: *user,
        };
        let rights = self
            .room_rights(watcher, &invocation.digest, (kind, id))
            .await?;
        let allowed = match need {
            Need::Read => rights.read,
            Need::Write => rights.write,
        };
        if !allowed {
            return Err(CapabilityError::Denied);
        }
        let room = Room {
            tenant: invocation.tenant.clone(),
            plugin: invocation.plugin.clone(),
            kind: kind.to_owned(),
            id: id.to_owned(),
        };
        let notices = EventBus::postgres(self.db.clone());
        Ok((LiveRooms::new(self.db.clone(), notices), room, *user))
    }

    pub async fn live_document(
        &self,
        invocation: &Invocation,
        kind: &str,
        id: &str,
    ) -> CapabilityResult<LiveDocument> {
        let (rooms, room, _) = self.room_of(invocation, kind, id, Need::Read).await?;
        rooms.read(&room).await.map_err(failed)
    }

    pub async fn seed_live_document(
        &self,
        invocation: &Invocation,
        kind: &str,
        id: &str,
        snapshot: &str,
    ) -> CapabilityResult<bool> {
        let (rooms, room, user) = self.room_of(invocation, kind, id, Need::Write).await?;
        rooms.seed(&room, user, snapshot).await.map_err(failed)
    }

    pub async fn revert_live_document(
        &self,
        invocation: &Invocation,
        kind: &str,
        id: &str,
    ) -> CapabilityResult<bool> {
        let (rooms, room, _) = self.room_of(invocation, kind, id, Need::Write).await?;
        rooms.revert(&room).await.map_err(failed)
    }

    pub async fn clear_live_document(
        &self,
        invocation: &Invocation,
        kind: &str,
        id: &str,
    ) -> CapabilityResult<()> {
        let (rooms, room, _) = self.room_of(invocation, kind, id, Need::Write).await?;
        rooms.clear(&room).await.map_err(failed)
    }
}
