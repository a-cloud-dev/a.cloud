use acloud_apps::{ComponentError, ComponentImport};
use acloud_plugins::package::ComponentAdmission;
use acloud_plugins::{PluginError, PluginManifest, unversioned};
use acloud_rights::require::FREE_INTERFACES;
use acloud_runtime::{Description, HostInterfaces, InterfaceKind};
use acloud_store::{Migration, Plan};

use super::HostSide;
use super::examined::Signed;
use super::provides::require_described;

#[derive(Debug, thiserror::Error)]
pub enum PackageError {
    #[error(transparent)]
    Package(#[from] PluginError),
    #[error(transparent)]
    Component(#[from] ComponentError),
    #[error("{0}")]
    Refused(String),
}

impl From<acloud_base::Error> for PackageError {
    fn from(error: acloud_base::Error) -> Self {
        Self::Component(error.into())
    }
}

pub(crate) async fn interfaces(
    host: &HostSide,
    package: Signed,
    (component, manifest): (&[u8], &PluginManifest),
) -> Result<(Vec<ComponentImport>, Vec<String>), PackageError> {
    let helper = acloud_runtime::compiler_program()
        .map_err(|error| PackageError::Refused(error.to_string()))?;
    let shape = host
        .examined
        .once(package, acloud_runtime::describe(&helper, component))
        .await
        .map_err(|error| PackageError::Refused(error.to_string()))?;
    require_listed_platform_imports(&host.interfaces, &shape, manifest)?;
    require_tools_export(&shape, manifest)?;
    require_ports(&shape, manifest)?;
    require_part(&shape, manifest)?;
    require_described(&shape, manifest)?;
    require_serve_export(&shape, manifest)?;
    Ok(declared(&shape, manifest))
}

fn require_listed_platform_imports(
    host: &HostInterfaces,
    shape: &Description,
    manifest: &PluginManifest,
) -> Result<(), PackageError> {
    let platform = shape.imports.iter().filter(|import| {
        import.kind == InterfaceKind::Platform && import.function_names().next().is_some()
    });
    for import in platform {
        let listed = import.name.split('@').next().unwrap_or_default();
        if !host.has(&import.name) {
            return Err(refused(
                &import.name,
                "this platform interface does not exist",
            ));
        }
        let scopes = &manifest.capabilities.scopes;
        if !FREE_INTERFACES.contains(&listed) && !scopes.iter().any(|scope| scope == listed) {
            return Err(refused(
                &import.name,
                "the manifest does not list this import",
            ));
        }
    }
    Ok(())
}

const TOOLS: &str = "acloud:platform/assistant-tools@";

fn require_tools_export(
    shape: &Description,
    manifest: &PluginManifest,
) -> Result<(), PackageError> {
    let exported = shape.exports.iter().any(|e| e.name.starts_with(TOOLS));
    if manifest.tools.is_empty() || exported {
        return Ok(());
    }
    Err(refused(
        "acloud:platform/assistant-tools",
        "the manifest lists tools and the component does not export them",
    ))
}

fn require_part(shape: &Description, manifest: &PluginManifest) -> Result<(), PackageError> {
    let mut found = shape.exports.iter().chain(&shape.imports);
    let is_permanent = found.any(|one| one.kind == InterfaceKind::Service);
    if is_permanent || (manifest.connects.is_empty() && manifest.lookups.is_none()) {
        return Ok(());
    }
    Err(refused(
        "acloud:service/part",
        "the manifest lists [connects] or [lookups] and the component has no permanent part",
    ))
}

fn require_ports(shape: &Description, manifest: &PluginManifest) -> Result<(), PackageError> {
    let mut found = shape.exports.iter().chain(&shape.imports);
    let is_permanent = found.any(|one| one.kind == InterfaceKind::Service);
    let reason = match (
        is_permanent,
        manifest.ports.is_empty() && manifest.workers.is_empty(),
    ) {
        (true, true) => "a permanent part needs [[ports]] or [[workers]] in the manifest",
        (false, false) => {
            "the manifest lists [[ports]] or [[workers]] and the component has no permanent part"
        }
        _ => return Ok(()),
    };
    Err(refused("acloud:service/part", reason))
}

const SERVE: &str = "acloud:serve/handler@";

fn require_serve_export(
    shape: &Description,
    manifest: &PluginManifest,
) -> Result<(), PackageError> {
    let exported = shape.exports.iter().any(|e| e.name.starts_with(SERVE));
    let handles = manifest.serves.iter().any(|one| one.redirect.is_none());
    if !handles || exported {
        return Ok(());
    }
    Err(refused(
        "acloud:serve/handler",
        "the manifest lists paths and the component does not answer them",
    ))
}

pub(crate) fn refused(interface: &str, reason: &str) -> PackageError {
    PackageError::Refused(format!("{interface}: {reason}"))
}

const CHECKED_HANDLERS: [&str; 3] = [
    "acloud:platform/search-source@",
    "acloud:platform/webhook-handler@",
    TOOLS,
];

fn is_checked(export: &str) -> bool {
    CHECKED_HANDLERS
        .iter()
        .any(|handler| export.starts_with(handler))
}

fn is_optional(manifest: &PluginManifest, interface: &str) -> bool {
    let name = unversioned(interface);
    let peer = name
        .strip_prefix("plugin:")
        .and_then(|rest| rest.split_once('/'))
        .map(|(plugin, _)| plugin);
    manifest
        .peers
        .optional
        .iter()
        .any(|found| found == name || Some(found.as_str()) == peer)
}

fn declared(shape: &Description, manifest: &PluginManifest) -> (Vec<ComponentImport>, Vec<String>) {
    let imports = shape
        .imports
        .iter()
        .filter(|import| {
            import.kind == InterfaceKind::Business && import.function_names().next().is_some()
        })
        .map(|import| {
            ComponentImport::new(import.name.clone(), !is_optional(manifest, &import.name))
        })
        .collect();
    let exports = shape
        .exports
        .iter()
        .filter(|export| export.kind == InterfaceKind::Business || is_checked(&export.name))
        .map(|export| export.name.clone())
        .collect();
    (imports, exports)
}

pub(crate) fn migrations(
    manifest: &PluginManifest,
    admitted: &ComponentAdmission,
) -> Result<Vec<Migration>, PackageError> {
    let migrations: Vec<Migration> = admitted
        .migrations()
        .iter()
        .map(|migration| Migration {
            number: migration.number,
            name: migration.name.clone(),
            statements: migration.statements.clone(),
        })
        .collect();
    let listed = manifest
        .capabilities
        .scopes
        .iter()
        .any(|scope| scope == "acloud:platform/sql");
    if !migrations.is_empty() && !listed {
        return Err(PackageError::Refused(
            "migrations need acloud:platform/sql in the manifest".to_owned(),
        ));
    }
    Plan::new(&migrations, None).map_err(|error| PackageError::Refused(error.to_string()))?;
    Ok(migrations)
}
