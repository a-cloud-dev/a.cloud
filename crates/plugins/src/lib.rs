pub mod artwork;
pub mod error;
pub mod listing;
pub mod manifest;
mod manifest_sections;
pub mod package;
pub mod registry;
pub mod sdk;

pub use error::{PluginError, Result};
pub use manifest::{PluginManifest, valid_plugin_id};
pub use manifest_sections::{
    CreatesSection, EventSection, JobSection, OpensSection, PeersSection, SubscriptionSection,
};
pub use package::{
    ComponentAdmission, PackageSignature, build_acpkg, require_public_key, sanitize_entry_path,
    sha256_hex, sign_bytes, verify_component_package, verify_signature,
};
#[cfg(feature = "runtime")]
pub use registry::{FetchIndexResult, RegistryClient};
pub use registry::{RegistryIndex, RegistryPackageEntry};
