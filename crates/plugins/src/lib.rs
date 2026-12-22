pub mod artwork;
#[cfg(feature = "runtime")]
pub mod capability;
pub mod error;
#[cfg(feature = "runtime")]
pub mod host_api;
#[cfg(feature = "runtime")]
mod host_ops;
#[cfg(feature = "runtime")]
pub mod http_sidecar;
pub mod listing;
#[cfg(feature = "runtime")]
pub mod manager;
pub mod manifest;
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
pub use package::{
    ExtractedPackage, PackageSignature, build_acpkg, require_public_key, sanitize_entry_path,
    sha256_hex, sign_bytes, verify_and_extract, verify_signature,
};
#[cfg(feature = "runtime")]
pub use registry::{FetchIndexResult, RegistryClient};
pub use registry::{RegistryIndex, RegistryPackageEntry};
#[cfg(feature = "runtime")]
pub use wasm::{DEFAULT_FUEL, WasmHost};
