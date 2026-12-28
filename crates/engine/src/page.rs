use acloud_apps::{ArtifactRef, Coding, ComponentPageRef, LivePage, Opened, SentBundle};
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

use super::answer::{PageAnswer, logo_address};
use super::failure::Failure;
use super::flight::Flight;
use super::generations::Lease;
use super::held_rooms::{Decided, Place, StreamPlace};
use super::page_wire::PageVisit;
use super::running::{Core, HANDLER_FUNCTION, PAGE_INTERFACE};

impl Core {
    pub(super) async fn digest_of(
        &self,
        lease: &Lease,
        plugin: &str,
        caller: &Caller,
    ) -> Result<String, Failure> {
        let mut c = self.cloud.connection().await?;
        acloud_apps::digest_of(&mut c, caller.scope.as_str(), lease.serving.number, plugin)
            .await?
            .ok_or(Failure::NoEndpoint)
    }

    async fn open_page(
        &self,
        lease: &Lease,
        plugin: &str,
        caller: &Caller,
    ) -> Result<(String, ComponentPageRef), Failure> {
        let running = (caller.scope.as_str(), lease.serving.number);
        let opened = {
            let mut c = self.cloud.connection().await?;
            acloud_apps::pages::opened(&mut c, running, plugin).await?
        };
        let Opened { digest, page } = opened.ok_or(Failure::NoEndpoint)?;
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
        Ok((digest, page.ok_or(Failure::NoEndpoint)?))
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

fn denied(denial: Denial) -> Failure {
    if denial.is_unavailable && !denial.is_provider_gone {
        return Failure::Stopped;
    }
    Failure::Call(acloud_runtime::Error::Denied(denial.to_string()))
}

pub enum Unheld {
    NoPerson,
    TooMany,
}

pub struct Visitor<'a> {
    pub caller: &'a Caller,
    pub session: SessionKey,
    pub origin: &'a Origin,
}

#[cfg(feature = "testing")]
impl super::Engine {
    pub async fn seats_in_use(&self) -> usize {
        let flight = self.flight().await;
        flight.map_or(0, |flight| flight.core().held_rooms.taken())
    }

    pub async fn every_free_seat(&self) -> Option<tokio::sync::OwnedSemaphorePermit> {
        let flight = self.flight().await.ok()?;
        flight.core().held_rooms.every_free_seat()
    }
}

impl Flight {
    pub async fn logo_of(&self, plugin: &str) -> Result<Option<String>, Failure> {
        let found =
            acloud_apps::artwork::logo(&mut *self.core().cloud.connection().await?, plugin).await?;
        Ok(found.map(|file| logo_address(plugin, &file.sha256)))
    }

    pub async fn may_open(&self, caller: &Caller, page: &LivePage) -> bool {
        let entry = entry(caller, page);
        self.core().authority.authorize_entry(&entry).await.is_ok()
    }

    pub async fn open_page(
        &self,
        plugin: &str,
        caller: &Caller,
    ) -> Result<ComponentPageRef, Failure> {
        let lease = self.lease().await?;
        let (_, page) = self.core().open_page(&lease, plugin, caller).await?;
        Ok(page)
    }

    pub async fn page_bundle(
        &self,
        plugin: &str,
        caller: &Caller,
        wanted: (&str, Option<Coding>),
    ) -> Result<SentBundle, Failure> {
        let lease = self.lease().await?;
        let core = self.core();
        let (digest, _) = core.open_page(&lease, plugin, caller).await?;
        let running = ArtifactRef::new(plugin, digest);
        acloud_apps::pages::bundle(
            &mut *core.cloud.connection().await?,
            (caller.scope.as_str(), &running),
            wanted,
        )
        .await?
        .ok_or(Failure::NoEndpoint)
    }

    pub async fn may_watch(
        &self,
        plugin: &str,
        caller: &Caller,
        subjects: &[&LiveSubject],
    ) -> Result<Vec<bool>, Failure> {
        let lease = self.lease().await?;
        let core = self.core();
        core.open_page(&lease, plugin, caller).await?;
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
            let may = core
                .services
                .capabilities
                .resources
                .may_watch(watcher, subject)
                .await;
            allowed.push(may.map_err(|_| Failure::Stopped)?);
        }
        Ok(allowed)
    }

    pub fn hold_stream(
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
        let held = self.core().held_rooms.open(stream, verdicts);
        held.ok_or(Unheld::TooMany)
    }

    pub fn hold_room(
        &self,
        stream: &StreamPlace,
        (member, room): (&str, &Room),
        told: RoomStanding,
    ) -> Option<Place> {
        let held = HeldRoom {
            kind: room.kind.clone(),
            id: room.id.clone(),
        };
        self.core().held_rooms.seat(stream, (member, held), told)
    }

    pub async fn room_access(
        &self,
        plugin: &str,
        caller: &Caller,
        (kind, id): (&str, &str),
    ) -> Result<(String, RoomRights), Failure> {
        let lease = self.lease().await?;
        let core = self.core();
        let (digest, page) = core.open_page(&lease, plugin, caller).await?;
        let version = page.version();
        let Identity::User(user) = &caller.identity else {
            return Ok((version, RoomRights::default()));
        };
        let watcher = Watcher {
            tenant: caller.tenant.as_str(),
            plugin,
            user: user.parse().unwrap_or_default(),
        };
        let resources = &core.services.capabilities.resources;
        let zone = caller.zone.as_str();
        let rights = room_rights_from(resources, zone, watcher, &digest, (kind, id))
            .await
            .map_err(|_| Failure::Stopped)?;
        Ok((version, rights))
    }

    pub async fn handle_page(
        &self,
        plugin: &str,
        caller: Caller,
        visit: PageVisit,
    ) -> Result<PageAnswer, Failure> {
        let lease = self.lease().await?;
        let cancel = CancellationToken::new();
        let answer = self
            .core()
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
        assert!(matches!(unknown, Failure::Stopped), "{unknown}");

        for refused in [Denial::new("no right"), Denial::provider_gone("off")] {
            let failure = denied(refused);
            assert!(matches!(failure, Failure::Call(_)), "{failure}");
        }
    }
}
