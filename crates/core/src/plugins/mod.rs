mod components;
mod data;
mod model;
mod store;

use sqlx::PgPool;

use crate::events::EventBus;

pub use components::{
    Activation, ArtifactRef, BoundEdge, ComponentArtifact, ComponentBlob, ComponentCandidate,
    ComponentEdge, ComponentError, ComponentFailure, ComponentGrant, ComponentGrantRecord,
    ComponentHop, ComponentImport, ComponentPlan, ComponentStaging, Cutover,
    DEFAULT_COMPONENT_SCOPE, Generation, Graph, InstalledComponent, KEPT_EARLIER_GENERATIONS,
    KNOWN_CAPABILITIES, LiveComponent, MAX_COMPONENT_DEPTH, MAX_COMPONENT_EDGES,
    MAX_COMPONENT_INTERFACES, MAX_COMPONENT_NODES, ResolveError, Rollback,
    SERVICE_IDENTITY_CAPABILITY, component_interface_offers, is_known_capability,
    resolve_components,
};
pub use model::{
    InstalledPlugin, NewEntityLink, NewInstalledPlugin, PluginCollectionRow, PluginConfigEntry,
    PluginEntityLink, PluginGrant, PluginMount, PluginOutboxEvent, PluginRegistry,
};

#[derive(Clone)]
pub struct Plugins {
    pub(crate) db: PgPool,
    pub(crate) events: EventBus,
}

impl Plugins {
    pub(crate) fn new(db: PgPool, events: EventBus) -> Self {
        Self { db, events }
    }
}
