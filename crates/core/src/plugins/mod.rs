pub mod artwork;
mod components;
mod installed;
mod model;
pub mod registries;
use acloud_base::rights::{Kept, Proof};
pub use artwork::{INSTALLED_ARTWORK, release_day};
use sqlx::PgPool;

pub(crate) use components::page_versions;
pub use components::{
    ArtifactRef, AssetVariant, BoundEdge, ComponentArtifact, ComponentBlob, ComponentCandidate,
    ComponentEdge, ComponentError, ComponentFailure, ComponentGrant, ComponentGrantRecord,
    ComponentImport, ComponentInstall, ComponentPage, ComponentPageRef, ComponentPlan,
    ComponentStaging, ComponentSubscription, Cutover, DEFAULT_COMPONENT_SCOPE,
    EARLIER_EDITION_SECONDS, EARLIER_EDITIONS, Expected, FORGET, Generation, Graph,
    InstalledComponent, KEPT_EARLIER_GENERATIONS, KeptGeneration, LeftData, LiveAsset, LivePage,
    MAX_COMPONENT_DEPTH, MAX_COMPONENT_EDGES, MAX_COMPONENT_INTERFACES, MAX_COMPONENT_NODES,
    OfferingApp, OpenPort, PermanentPart, PrincipalClaim, RequestedCapability, ResolveError,
    Schema, ServedPath, ServedTable, Standing, StoredAsset, To, Trust, Which, approve, approved,
    blobs, component_interface_offers, digest_of, forget, generation, grant, granted, holds,
    install, kept, left_behind, offering_apps, pages, permanent_parts, plan, plan_switch, planned,
    platform_event_sentence, prepare, preview, principal_claims, record_failure, releases,
    resolve_components, revoke, stage, standing, subscribe, subscriptions, switch, trust, trusted,
    trusts, turn, uninstall,
};
pub use installed::{installed, installed_app};
pub use model::{InstalledPlugin, PluginArtwork, PluginRegistry, is_registry_key};

#[derive(Clone)]
pub struct Served {
    db: PgPool,
    served: Kept<components::Loaded>,
}

#[derive(Clone)]
pub struct Plugins {
    pub served: Served,
    db: PgPool,
    proof: Proof,
}

impl Plugins {
    pub(crate) fn new(db: PgPool, proof: Proof) -> Self {
        Self {
            served: Served {
                db: db.clone(),
                served: Kept::under(proof.clone()),
            },
            db,
            proof,
        }
    }

    #[must_use]
    pub fn proof(&self) -> Proof {
        self.proof.clone()
    }
}
