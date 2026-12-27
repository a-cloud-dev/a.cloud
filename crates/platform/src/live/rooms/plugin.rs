use acloud_core::capabilities::authorization::room_rights;
use sqlx::PgPool;

use super::{LiveDocument, LiveRooms, Room};
use acloud_core::events::EventBus;
use acloud_rights::resources::{Resources, Watcher};
use acloud_rights::{
    Call as Invocation, Error as CapabilityError, Principal, Result as CapabilityResult, Rights,
};

enum Need {
    Read,
    Write,
}

fn failed(error: acloud_base::Error) -> CapabilityError {
    match error {
        acloud_base::Error::Invalid { field, reason } => {
            CapabilityError::Invalid(format!("{field}: {reason}"))
        }
        acloud_base::Error::QuotaExceeded => CapabilityError::Limit("the storage is full".into()),
        error => {
            tracing::error!(%error, "a live document could not be reached");
            CapabilityError::Unavailable
        }
    }
}

#[derive(Clone)]
pub struct LiveDocuments {
    db: PgPool,
    resources: Resources,
}

impl LiveDocuments {
    pub fn new(rights: Rights) -> Self {
        Self {
            db: rights.db().clone(),
            resources: Resources::new(rights),
        }
    }

    async fn room_of(
        &self,
        by: &Invocation,
        (kind, id): (&str, &str),
        need: Need,
    ) -> CapabilityResult<(LiveRooms, Room, i64)> {
        let Principal::User(user) = &by.principal else {
            return Err(CapabilityError::Denied);
        };
        let watcher = Watcher {
            tenant: &by.tenant,
            plugin: &by.plugin,
            user: *user,
        };
        let rights = room_rights(&self.resources, watcher, &by.digest, (kind, id)).await?;
        let allowed = match need {
            Need::Read => rights.read,
            Need::Write => rights.write,
        };
        if !allowed {
            return Err(CapabilityError::Denied);
        }
        let room = Room {
            tenant: by.tenant.clone(),
            plugin: by.plugin.clone(),
            kind: kind.to_owned(),
            id: id.to_owned(),
        };
        let notices = EventBus::postgres(self.db.clone());
        Ok((LiveRooms::new(self.db.clone(), notices), room, *user))
    }

    pub async fn read(
        &self,
        by: &Invocation,
        about: (&str, &str),
    ) -> CapabilityResult<LiveDocument> {
        let (rooms, room, _) = self.room_of(by, about, Need::Read).await?;
        rooms.read(&room).await.map_err(failed)
    }

    pub async fn seed(
        &self,
        by: &Invocation,
        about: (&str, &str),
        snapshot: &str,
    ) -> CapabilityResult<bool> {
        let (rooms, room, user) = self.room_of(by, about, Need::Write).await?;
        rooms.seed(&room, user, snapshot).await.map_err(failed)
    }

    pub async fn revert(&self, by: &Invocation, about: (&str, &str)) -> CapabilityResult<bool> {
        let (rooms, room, _) = self.room_of(by, about, Need::Write).await?;
        rooms.revert(&room).await.map_err(failed)
    }

    pub async fn clear(&self, by: &Invocation, about: (&str, &str)) -> CapabilityResult<()> {
        let (rooms, room, _) = self.room_of(by, about, Need::Write).await?;
        rooms.clear(&room).await.map_err(failed)
    }
}
