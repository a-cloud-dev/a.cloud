mod artwork;
mod components;
mod model;
mod rights;
mod store;
pub use artwork::{INSTALLED_ARTWORK, release_day};
use sqlx::PgPool;

pub(crate) use components::page_versions;
pub use components::{
    Activation, AllowedOutgoing, ArtifactRef, AssetVariant, BoundEdge, CapabilitySentence,
    ComponentArtifact, ComponentBlob, ComponentCandidate, ComponentEdge, ComponentError,
    ComponentFailure, ComponentGrant, ComponentGrantRecord, ComponentHop, ComponentImport,
    ComponentInstall, ComponentPage, ComponentPageRef, ComponentPlan, ComponentRefusal,
    ComponentRefusals, ComponentStaging, ComponentSubscription, Cutover, DEFAULT_COMPONENT_SCOPE,
    EARLIER_EDITION_SECONDS, EARLIER_EDITIONS, Generation, Graph, InstalledComponent,
    KEPT_EARLIER_GENERATIONS, KNOWN_CAPABILITIES, LeftData, LiveAsset, LivePage,
    MAX_COMPONENT_DEPTH, MAX_COMPONENT_EDGES, MAX_COMPONENT_INTERFACES, MAX_COMPONENT_NODES,
    OfferingApp, OpenPort, OutgoingRight, PermanentPart, PrincipalClaim, RequestedCapability,
    ResolveError, Rollback, SERVICE_IDENTITY_CAPABILITY, ServedPath, ServedTable, StoredAsset,
    capability_sentence, component_interface_offers, is_known_capability, is_port_capability,
    platform_event_sentence, port_capability, resolve_components,
};
pub use model::{InstalledPlugin, PluginArtwork, PluginRegistry, is_registry_key};
pub use rights::{
    Actor, PROVIDER_OFF, Proof, Raise, Rights, Settlement, Standing, Verdict, WITHDRAWN_WITHIN,
    Who, noting_rights,
};
pub(crate) use rights::{Entries, Kept, commit_rights, commit_rights_of};

#[derive(Clone)]
pub struct Plugins {
    pub(crate) db: PgPool,
    proof: Proof,
    served: Kept<components::Loaded>,
}

impl Plugins {
    pub(crate) fn new(db: PgPool, proof: Proof) -> Self {
        Self {
            db,
            served: Kept::under(proof.clone()),
            proof,
        }
    }

    #[must_use]
    pub fn proof(&self) -> Proof {
        self.proof.clone()
    }
}
