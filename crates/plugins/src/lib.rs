pub mod artwork;
pub mod error;
#[path = "../../base/src/hidden.rs"]
mod hidden;
mod ids;
pub mod listing;
pub mod manifest;
mod manifest_sections;
pub mod offers;
pub mod package;
pub mod registry;
pub mod served;

pub use error::{PluginError, Result};
pub use manifest::{PluginManifest, unversioned};
pub use manifest_sections::{
    AppSection, BeginsSection, ConnectSection, CreatesSection, DavSection, EventSection, Hosts,
    JobSection, LookupsSection, OpensSection, OwnKey, PeersSection, PortEncryption, PortSection,
    PrincipalProperty, ProvidesSection, ReadsAllSection, ServeSection, SigningSection,
    SubscriptionSection, Taken, ToolAccess, ToolSection,
};
pub use package::{
    ComponentAdmission, KEPT_PORTS, PackageSignature, TOOLS_SCOPE, build_acpkg, check_tool_input,
    is_field_interface, require_public_key, sanitize_entry_path, sha256_hex, sign_bytes,
    verify_component_package, verify_signature,
};
pub use registry::{
    AuthorSignature, KeyChange, RegistryIndex, RegistryPackageEntry, RegistryToken, TokenFault,
    WithdrawnEntry,
};
pub use registry::{FetchIndexResult, RegistryClient};
