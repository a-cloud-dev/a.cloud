mod artwork;
mod components;
mod model;
mod rights;
mod store;
pub use artwork::{INSTALLED_ARTWORK, release_day};
use std::sync::{Arc, Mutex};

use sqlx::PgPool;

pub use components::{
    Activation, AllowedOutgoing, ArtifactRef, AssetVariant, BoundEdge, CapabilitySentence,
    ComponentArtifact, ComponentBlob, ComponentCandidate, ComponentEdge, ComponentError,
    ComponentFailure, ComponentGrant, ComponentGrantRecord, ComponentHop, ComponentImport,
    ComponentInstall, ComponentPage, ComponentPageRef, ComponentPlan, ComponentRefusal,
    ComponentRefusals, ComponentStaging, ComponentSubscription, Cutover, DEFAULT_COMPONENT_SCOPE,
    Generation, Graph, InstalledComponent, KEPT_EARLIER_GENERATIONS, KNOWN_CAPABILITIES, LiveAsset,
    LivePage, MAX_COMPONENT_DEPTH, MAX_COMPONENT_EDGES, MAX_COMPONENT_INTERFACES,
    MAX_COMPONENT_NODES, OfferingApp, OpenPort, OutgoingRight, PermanentPart, PrincipalClaim,
    RequestedCapability, ResolveError, Rollback, SERVICE_IDENTITY_CAPABILITY, ServedPath,
    ServedTable, StoredAsset, capability_sentence, component_interface_offers, is_known_capability,
    is_port_capability, platform_event_sentence, port_capability, resolve_components,
};
pub use model::{InstalledPlugin, PluginArtwork, PluginRegistry, is_registry_key};
pub use rights::{Actor, PROVIDER_OFF, Raise, Rights, Settlement, Verdict, Who, noting_rights};
pub(crate) use rights::{CHANNEL_RIGHTS, commit_rights};

#[derive(Clone)]
pub struct Plugins {
    pub(crate) db: PgPool,
    served: Arc<Mutex<Option<components::Loaded>>>,
}

impl Plugins {
    pub(crate) fn new(db: PgPool) -> Self {
        Self {
            db,
            served: Arc::default(),
        }
    }
}
