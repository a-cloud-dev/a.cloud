#[cfg(feature = "runtime")]
pub mod capability;
pub mod error;
#[cfg(feature = "runtime")]
pub mod host_api;
#[cfg(feature = "runtime")]
mod host_ops;
#[cfg(feature = "runtime")]
pub mod http_sidecar;
#[cfg(feature = "runtime")]
pub mod manager;
pub mod manifest;
mod manifest_sections;
#[cfg(feature = "runtime")]
mod manifest_views;
pub mod package;
pub mod registry;
pub mod sdk;
#[cfg(feature = "runtime")]
mod slots;
#[cfg(feature = "runtime")]
pub mod wasm;

#[cfg(feature = "runtime")]
pub use capability::CapabilityGuard;
pub use error::{PluginError, Result};
#[cfg(feature = "runtime")]
pub use http_sidecar::HttpSidecar;
#[cfg(feature = "runtime")]
pub use manager::{InstallOptions, LoadedPlugin, PluginManager};
pub use manifest::{
    EditorContribution, PluginManifest, SlotContribution, ToolContribution, valid_plugin_id,
};
pub use manifest_sections::{
    ChangelogSection, EventSection, JobSection, PeersSection, ScreenshotSection,
    SubscriptionSection,
};
pub use package::{
    ExtractedPackage, build_acpkg, sanitize_entry_path, sha256_hex, sign_bytes, verify_and_extract,
    verify_signature,
};
pub use registry::RegistryPackageEntry;
#[cfg(feature = "runtime")]
pub use registry::{FetchIndexResult, RegistryClient};
#[cfg(feature = "runtime")]
pub use wasm::{DEFAULT_FUEL, WasmHost};
