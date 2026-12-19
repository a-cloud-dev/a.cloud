pub mod capability;
pub mod error;
pub mod http_sidecar;
pub mod manager;
pub mod manifest;
pub mod package;
pub mod registry;
pub mod sdk;
mod slots;
pub mod wasm;

pub use capability::CapabilityGuard;
pub use error::{PluginError, Result};
pub use http_sidecar::HttpSidecar;
pub use manager::{InstallOptions, LoadedPlugin, PluginManager};
pub use manifest::{PluginManifest, SlotContribution, ToolContribution, valid_plugin_id};
pub use package::{
    ExtractedPackage, build_acpkg, sanitize_entry_path, sha256_hex, sign_bytes, verify_and_extract,
    verify_signature,
};
pub use registry::{RegistryClient, RegistryPackageEntry};
pub use wasm::{DEFAULT_FUEL, WasmHost};
