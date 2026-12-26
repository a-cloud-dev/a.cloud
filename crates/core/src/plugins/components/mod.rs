mod approvals;
mod artifacts;
mod assets;
mod audit;
mod claims;
mod earlier;
mod error;
mod generations;
mod grants;
mod held;
mod install;
mod interface;
mod inventory;
mod left;
mod live;
mod order;
pub mod pages;
mod permanent;
mod resolve;
mod schema;
mod served_table;
mod serving;
mod staging_checks;
mod subscriptions;
mod switch;
mod tools;
mod turn;

pub use approvals::approve;
pub use artifacts::{ComponentArtifact, ComponentStaging, Trust, stage, trust, trusts};
pub use assets::{AssetVariant, LiveAsset, StoredAsset};
pub use claims::{PrincipalClaim, ServedPath, principal_claims};
pub use earlier::{EARLIER_EDITION_SECONDS, EARLIER_EDITIONS};
pub use error::ComponentError;
pub use generations::{Generation, KEPT_EARLIER_GENERATIONS};
pub use grants::{ComponentGrant, grant, holds, revoke};
pub use install::{ComponentInstall, RequestedCapability, install, plan, preview};
pub use inventory::{
    ComponentGrantRecord, InstalledComponent, approved, component_interface_offers, granted,
    releases, trusted,
};
pub use left::{FORGET, LeftData, forget, left_behind};
pub use live::digest_of;
pub(crate) use pages::page_versions;
pub use pages::{ComponentPage, ComponentPageRef, LivePage};
pub use permanent::{OpenPort, PermanentPart, permanent_parts};
pub use resolve::{
    ArtifactRef, BoundEdge, ComponentCandidate, ComponentEdge, ComponentImport, Graph,
    MAX_COMPONENT_DEPTH, MAX_COMPONENT_EDGES, MAX_COMPONENT_INTERFACES, MAX_COMPONENT_NODES,
    ResolveError, resolve_components,
};
pub use schema::{Schema, planned, prepare};
pub(crate) use served_table::Loaded;
pub use served_table::ServedTable;
pub use switch::{ComponentPlan, Cutover, Expected, To, plan_switch, switch};
pub use tools::{OfferingApp, offering_apps};
pub use turn::{turn, uninstall};

pub use serving::{
    ComponentBlob, ComponentFailure, KeptGeneration, Standing, Which, blobs, generation, kept,
    record_failure, standing,
};
pub use subscriptions::{ComponentSubscription, platform_event_sentence, subscribe, subscriptions};

pub const DEFAULT_COMPONENT_SCOPE: &str = "default";
const MAX_SCOPE: usize = 64;

fn check_scope(scope: &str) -> crate::Result<()> {
    let is_valid = (1..=MAX_SCOPE).contains(&scope.len())
        && scope
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_');
    if is_valid {
        Ok(())
    } else {
        Err(crate::Error::invalid(
            "scope",
            "use 1 to 64 lowercase letters, digits, - or _",
        ))
    }
}
