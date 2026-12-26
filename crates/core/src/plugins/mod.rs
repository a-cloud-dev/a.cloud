pub mod artwork;
mod components;
mod installed;
mod model;
pub mod registries;
mod rights;
use acloud_base::rights::{Kept, Proof};
pub use artwork::{INSTALLED_ARTWORK, release_day};
use sqlx::PgPool;

pub(crate) use components::page_versions;
pub use components::{
    AllowedOutgoing, ArtifactRef, AssetVariant, BoundEdge, CapabilitySentence, ComponentArtifact,
    ComponentBlob, ComponentCandidate, ComponentEdge, ComponentError, ComponentFailure,
    ComponentGrant, ComponentGrantRecord, ComponentHop, ComponentImport, ComponentInstall,
    ComponentPage, ComponentPageRef, ComponentPlan, ComponentRefusal, ComponentRefusals,
    ComponentStaging, ComponentSubscription, Cutover, DEFAULT_COMPONENT_SCOPE,
    EARLIER_EDITION_SECONDS, EARLIER_EDITIONS, Expected, Generation, Graph, InstalledComponent,
    KEPT_EARLIER_GENERATIONS, KNOWN_CAPABILITIES, KeptGeneration, LeftData, LiveAsset, LivePage,
    MAX_COMPONENT_DEPTH, MAX_COMPONENT_EDGES, MAX_COMPONENT_INTERFACES, MAX_COMPONENT_NODES,
    OfferingApp, OpenPort, OutgoingRight, PermanentPart, PrincipalClaim, RequestedCapability,
    ResolveError, SERVICE_IDENTITY_CAPABILITY, Schema, ServedPath, ServedTable, Standing,
    StoredAsset, To, Which, approved, blobs, capability_sentence, component_interface_offers,
    digest_of, generation, granted, is_known_capability, is_port_capability, kept, left_behind,
    offering_apps, outgoing, pages, permanent_parts, planned, platform_event_sentence,
    port_capability, port_holder, prepare, principal_claims, refusals, releases,
    resolve_components, standing, subscriptions, switch, trusted, trusts, turn, uninstall,
};
pub use installed::{installed, installed_app};
pub use model::{InstalledPlugin, PluginArtwork, PluginRegistry, is_registry_key};
pub(crate) use rights::Entries;
pub use rights::{Actor, PROVIDER_OFF, Rights, Verdict, Who};

#[derive(Clone)]
pub struct Registries {
    db: PgPool,
}

#[derive(Clone)]
pub struct Artwork {
    db: PgPool,
}

#[derive(Clone)]
pub struct Installer {
    db: PgPool,
}

#[derive(Clone)]
pub struct Permissions {
    db: PgPool,
}

#[derive(Clone)]
pub struct Generations {
    db: PgPool,
}

#[derive(Clone)]
pub struct Served {
    db: PgPool,
    served: Kept<components::Loaded>,
}

#[derive(Clone)]
pub struct Plugins {
    pub registries: Registries,
    pub artwork: Artwork,
    pub installer: Installer,
    pub permissions: Permissions,
    pub generations: Generations,
    pub served: Served,
    proof: Proof,
}

impl Plugins {
    pub(crate) fn new(db: PgPool, proof: Proof) -> Self {
        Self {
            registries: Registries { db: db.clone() },
            artwork: Artwork { db: db.clone() },
            installer: Installer { db: db.clone() },
            permissions: Permissions { db: db.clone() },
            generations: Generations { db: db.clone() },
            served: Served {
                db,
                served: Kept::under(proof.clone()),
            },
            proof,
        }
    }

    #[must_use]
    pub fn proof(&self) -> Proof {
        self.proof.clone()
    }
}
