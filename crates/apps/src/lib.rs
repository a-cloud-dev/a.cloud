mod artifacts;
pub mod artwork;
mod assets;
pub mod authors;
mod brought;
mod claims;
pub mod door;
mod earlier;
mod error;
mod files;
mod generations;
mod going_back;
mod held;
pub mod index_age;
mod install;
mod installed;
mod interface;
mod inventory;
mod judge;
mod kept_encodings;
mod left;
mod live;
pub mod management;
mod many;
mod model;
pub mod one_managed;
mod order;
pub mod pages;
mod permanent;
mod permit;
mod placing;
pub mod pools;
mod reach;
pub mod registries;
pub mod registry_token;
mod resolve;
mod runs;
mod schema;
mod served_table;
mod serving;
pub mod settings;
mod smaller;
mod staging_checks;
pub mod stopped;
mod subscriptions;
mod switch;
mod to_install;
mod tools;
mod trust;
mod turn;
mod versions;
mod widens;
mod wired;
pub mod withdrawals;

pub use artifacts::{ComponentArtifact, ComponentStaging, Returned, stage};
pub use artwork::{INSTALLED_ARTWORK, release_day};
pub use assets::{AssetVariant, LiveAsset, StoredAsset};
pub use authors::{Author, KeyChange};
pub use brought::{Brought, bring_in};
pub use claims::{PrincipalClaim, ServedPath, principal_claims};
pub use earlier::{EARLIER_EDITION_SECONDS, EARLIER_EDITIONS};
pub use error::ComponentError;
pub use files::PackageFile;
pub use generations::{Generation, KEPT_EARLIER_GENERATIONS};
pub use index_age::IndexFault;
pub use install::{ComponentInstall, RequestedCapability, install, plan, preview};
pub use installed::{
    DeviceStoreRight, device_store, installed, installed_app, shown_name, shown_name_in,
};
pub use inventory::{
    ComponentGrantRecord, InstalledComponent, approved, component_interface_offers, granted,
    releases, trusted,
};
pub use kept_encodings::{KeptEncoding, kept_encodings};
pub use left::{FORGET, LeftData, forget, left_behind};
pub use live::digest_of;
pub use many::{ComponentSet, Switched, switch_set};
pub use model::{InstalledPlugin, PluginArtwork, PluginRegistry, is_registry_key};
pub use pages::{
    Bundle, Coding, ComponentPage, ComponentPageRef, LivePage, Opened, SentBundle, page_versions,
};
pub use permanent::{OpenPort, PermanentPart, permanent_parts};
pub use permit::{Change, ComponentGrant, permit};
pub use reach::more_by_itself;
pub use resolve::{
    ArtifactRef, BoundEdge, ComponentCandidate, ComponentEdge, ComponentImport, Graph,
    MAX_COMPONENT_DEPTH, MAX_COMPONENT_EDGES, MAX_COMPONENT_INTERFACES, MAX_COMPONENT_NODES,
    ResolveError, resolve_components,
};
pub use runs::{
    GivenUp, Running, Unfinished, begin_run, end_run, give_up_runs, give_up_set, running_sets,
    undo_run, unfinished,
};
pub use schema::{Schema, planned, prepare};
pub use served_table::{LiveBegins, LiveOpener, Served, ServedTable};
pub use switch::{ComponentPlan, Cutover, Expected, To, plan_switch, switch};
pub use to_install::{Code, Install};
pub use tools::{OfferingApp, offering_apps};
pub use trust::{Trust, trust, trusts};
pub use turn::{turn, uninstall};
pub use versions::{remove_outdated, require_stored};
pub use widens::{WIDENS, Widens};

pub use serving::{
    ComponentBlob, KeptGeneration, Standing, Which, blobs, current, generation, kept, standing,
};
pub use smaller::{brotli_of, gzip_of};
pub use subscriptions::{ComponentSubscription, hear, platform_event_sentence, subscriptions};

pub const DEFAULT_COMPONENT_SCOPE: &str = "default";
const MAX_SCOPE: usize = 64;

fn check_scope(scope: &str) -> acloud_base::Result<()> {
    let is_valid = (1..=MAX_SCOPE).contains(&scope.len())
        && scope
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_');
    if is_valid {
        Ok(())
    } else {
        Err(acloud_base::Error::invalid(
            "scope",
            "use 1 to 64 lowercase letters, digits, - or _",
        ))
    }
}
