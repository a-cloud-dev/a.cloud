use acloud_apps::{ArtifactRef, ComponentPageRef, LivePage};
use acloud_core::capabilities::authorization::room_rights_from;
use acloud_core::capabilities::{HeldRoom, HeldStream, RoomRights, RoomStanding};
use acloud_core::identity::SessionKey;
use acloud_platform::Room;
use acloud_rights::resources::{LiveSubject, Watcher};
use acloud_rights::zones::Origin;
use acloud_runtime::{
    Authorizer, Caller, Denial, Digest, EntryRequest, GenerationId, Identity, PluginId,
};
use tokio::sync::mpsc::UnboundedSender;
use tokio_util::sync::CancellationToken;

use super::engine::{Engine, HANDLER_FUNCTION, PAGE_INTERFACE};
use super::failure::RuntimeFailure;
use super::flight::Flight;
use super::generations::Lease;
use super::held_rooms::{Decided, Place, StreamPlace};
use super::page_wire::PageVisit;
use crate::support::plugin_page::{PageAnswer, logo_address};

impl Engine {
    pub(super) async fn digest_of(
        &self,
        lease: &Lease,
        plugin: &str,
        caller: &Caller,
    ) -> Result<String, RuntimeFailure> {
        let mut c = self.cloud.connection().await?;
        acloud_apps::digest_of(&mut c, caller.scope.as_str(), lease.serving.number, plugin)
            .await?
            .ok_or(RuntimeFailure::NoEndpoint)
    }

    async fn open_page(
        &self,
        lease: &Lease,
        plugin: &str,
        caller: &Caller,
    ) -> Result<(String, ComponentPageRef), RuntimeFailure> {
        let digest = self.digest_of(lease, plugin, caller).await?;
        let entry = EntryRequest {
            caller: caller.clone(),
            generation: lease.serving.id.clone(),
            plugin: PluginId::new(plugin),
            digest: Digest::new(digest.clone()),
            interface: PAGE_INTERFACE.to_owned(),
            function: HANDLER_FUNCTION.to_owned(),
        };
        self.authority
            .authorize_entry(&entry)
            .await
            .map_err(denied)?;
        let page = acloud_apps::pages::page(&mut *self.cloud.connection().await?, plugin, &digest)
            .await?
            .ok_or(RuntimeFailure::NoEndpoint)?;
        Ok((digest, page))
    }
}

fn entry(caller: &Caller, page: &LivePage) -> EntryRequest {
    EntryRequest {
        caller: caller.clone(),
        generation: GenerationId::numbered(page.generation, 0),
        plugin: PluginId::new(page.plugin.as_str()),
        digest: Digest::new(page.digest.clone()),
        interface: PAGE_INTERFACE.to_owned(),
        function: HANDLER_FUNCTION.to_owned(),
    }
}

fn denied(denial: Denial) -> RuntimeFailure {
    if denial.is_unavailable && !denial.is_provider_gone {
        return RuntimeFailure::Stopped;
    }
    RuntimeFailure::Call(acloud_runtime::Error::Denied(denial.to_string()))
}

pub(crate) enum Unheld {
    NoPerson,
    TooMany,
}

pub(crate) struct Visitor<'a> {
    pub(crate) caller: &'a Caller,
    pub(crate) session: SessionKey,
    pub(crate) origin: &'a Origin,
}

#[cfg(feature = "testing")]
impl super::ComponentRuntime {
    pub(crate) async fn seats_in_use(&self) -> usize {
        let flight = self.flight().await;
        flight.map_or(0, |flight| flight.engine().held_rooms.taken())
    }

    pub(crate) async fn every_free_seat(&self) -> Option<tokio::sync::OwnedSemaphorePermit> {
        let flight = self.flight().await.ok()?;
        flight.engine().held_rooms.every_free_seat()
    }
}

impl Flight {
    pub(crate) async fn logo_of(&self, plugin: &str) -> Result<Option<String>, RuntimeFailure> {
        let found =
            acloud_apps::artwork::logo(&mut *self.engine().cloud.connection().await?, plugin)
                .await?;
        Ok(found.map(|file| logo_address(plugin, &file.sha256)))
    }

    pub(crate) async fn may_open(&self, caller: &Caller, page: &LivePage) -> bool {
        let entry = entry(caller, page);
        self.engine()
            .authority
            .authorize_entry(&entry)
            .await
            .is_ok()
    }

    pub(crate) async fn open_page(
        &self,
        plugin: &str,
        caller: &Caller,
    ) -> Result<ComponentPageRef, RuntimeFailure> {
        let lease = self.lease().await?;
        let (_, page) = self.engine().open_page(&lease, plugin, caller).await?;
        Ok(page)
    }

    pub(crate) async fn page_bundle(
        &self,
        plugin: &str,
        caller: &Caller,
        bundle_digest: &str,
    ) -> Result<Vec<u8>, RuntimeFailure> {
        let lease = self.lease().await?;
        let engine = self.engine();
        let (digest, _) = engine.open_page(&lease, plugin, caller).await?;
        let running = ArtifactRef::new(plugin, digest);
        acloud_apps::pages::bundle(
            &mut *engine.cloud.connection().await?,
            (caller.scope.as_str(), &running),
            bundle_digest,
        )
        .await?
        .ok_or(RuntimeFailure::NoEndpoint)
    }

    pub(crate) async fn may_watch(
        &self,
        plugin: &str,
        caller: &Caller,
        subjects: &[&LiveSubject],
    ) -> Result<Vec<bool>, RuntimeFailure> {
        let lease = self.lease().await?;
        let engine = self.engine();
        engine.open_page(&lease, plugin, caller).await?;
        let Identity::User(user) = &caller.identity else {
            return Ok(vec![false; subjects.len()]);
        };
        let watcher = Watcher {
            tenant: caller.tenant.as_str(),
            plugin,
            user: user.parse().unwrap_or_default(),
        };
        let mut allowed = Vec::with_capacity(subjects.len());
        for subject in subjects {
            let may = engine
                .services
                .capabilities
                .resources
                .may_watch(watcher, subject)
                .await;
            allowed.push(may.map_err(|_| RuntimeFailure::Stopped)?);
        }
        Ok(allowed)
    }

    pub(crate) fn hold_stream(
        &self,
        plugin: &str,
        visitor: Visitor<'_>,
        verdicts: UnboundedSender<Decided>,
    ) -> Result<StreamPlace, Unheld> {
        let Identity::User(user) = &visitor.caller.identity else {
            return Err(Unheld::NoPerson);
        };
        let stream = HeldStream {
            scope: visitor.caller.scope.as_str().to_owned(),
            tenant: visitor.caller.tenant.as_str().to_owned(),
            plugin: plugin.to_owned(),
            user: user.parse().map_err(|_| Unheld::NoPerson)?,
            session: visitor.session,
            origin: visitor.origin.clone(),
            rooms: Vec::new(),
        };
        let held = self.engine().held_rooms.open(stream, verdicts);
        held.ok_or(Unheld::TooMany)
    }

    pub(crate) fn hold_room(
        &self,
        stream: &StreamPlace,
        (member, room): (&str, &Room),
        told: RoomStanding,
    ) -> Option<Place> {
        let held = HeldRoom {
            kind: room.kind.clone(),
            id: room.id.clone(),
        };
        self.engine().held_rooms.seat(stream, (member, held), told)
    }

    pub(crate) async fn room_access(
        &self,
        plugin: &str,
        caller: &Caller,
        (kind, id): (&str, &str),
    ) -> Result<(String, RoomRights), RuntimeFailure> {
        let lease = self.lease().await?;
        let engine = self.engine();
        let (digest, page) = engine.open_page(&lease, plugin, caller).await?;
        let version = page.version();
        let Identity::User(user) = &caller.identity else {
            return Ok((version, RoomRights::default()));
        };
        let watcher = Watcher {
            tenant: caller.tenant.as_str(),
            plugin,
            user: user.parse().unwrap_or_default(),
        };
        let resources = &engine.services.capabilities.resources;
        let zone = caller.zone.as_str();
        let rights = room_rights_from(resources, zone, watcher, &digest, (kind, id))
            .await
            .map_err(|_| RuntimeFailure::Stopped)?;
        Ok((version, rights))
    }

    pub(crate) async fn handle_page(
        &self,
        plugin: &str,
        caller: Caller,
        visit: PageVisit,
    ) -> Result<PageAnswer, RuntimeFailure> {
        let lease = self.lease().await?;
        let cancel = CancellationToken::new();
        let answer = self
            .engine()
            .handle_page(&lease, plugin, caller.clone(), visit, cancel)
            .await?;
        self.warn_of_unkept(plugin, &caller, &answer).await;
        Ok(answer)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_right_that_could_not_be_looked_up_is_not_refused() {
        let unknown = denied(Denial::unavailable("no database"));
        assert!(matches!(unknown, RuntimeFailure::Stopped), "{unknown}");

        for refused in [Denial::new("no right"), Denial::provider_gone("off")] {
            let failure = denied(refused);
            assert!(matches!(failure, RuntimeFailure::Call(_)), "{failure}");
        }
    }
}
