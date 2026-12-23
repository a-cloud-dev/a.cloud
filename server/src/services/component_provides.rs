use std::collections::BTreeSet;

use acloud_plugins::{PluginManifest, ProvidesSection, is_field_interface, unversioned};
use acloud_runtime::{ComponentShape, InterfaceKind, InterfaceShape};

use super::component_packages::{StagingError, refused};

const OWN_INTERFACES: &str = "plugin:";

pub(super) fn require_described(
    shape: &ComponentShape,
    manifest: &PluginManifest,
) -> Result<(), StagingError> {
    for provided in &manifest.provides {
        require_same_functions(shape, provided)?;
    }
    let unlisted = fields(&shape.exports).find(|export| {
        is_field_interface(unversioned(&export.name))
            && !export.name.starts_with(OWN_INTERFACES)
            && manifest.provided(&export.name).is_none()
    });
    if let Some(export) = unlisted {
        return Err(refused(
            &export.name,
            "the component exports it and the manifest does not describe it in provides",
        ));
    }
    require_connected(shape, manifest)
}

fn fields(found: &[InterfaceShape]) -> impl Iterator<Item = &InterfaceShape> {
    found.iter().filter(|interface| {
        interface.kind == InterfaceKind::Business && interface.function_names().next().is_some()
    })
}

fn require_same_functions(
    shape: &ComponentShape,
    provided: &ProvidesSection,
) -> Result<(), StagingError> {
    let exported: BTreeSet<&str> = fields(&shape.exports)
        .filter(|export| unversioned(&export.name) == provided.interface)
        .flat_map(InterfaceShape::function_names)
        .collect();
    let listed: BTreeSet<&str> = provided
        .reads
        .iter()
        .chain(&provided.changes)
        .map(String::as_str)
        .collect();
    if let Some(unlisted) = exported.difference(&listed).next() {
        return Err(refused(
            &format!("{}#{unlisted}", provided.interface),
            "the function is listed neither in reads nor in changes",
        ));
    }
    if let Some(missing) = listed.difference(&exported).next() {
        return Err(refused(
            &format!("{}#{missing}", provided.interface),
            "the manifest lists the function and the component does not export it",
        ));
    }
    Ok(())
}

fn require_connected(
    shape: &ComponentShape,
    manifest: &PluginManifest,
) -> Result<(), StagingError> {
    let unconnected = manifest
        .subscriptions
        .iter()
        .map(|one| one.source.as_str())
        .filter(|source| source.contains(':'))
        .find(|source| !fields(&shape.imports).any(|import| unversioned(&import.name) == *source));
    match unconnected {
        Some(source) => Err(refused(
            source,
            "the app listens to its events and does not import it",
        )),
        None => Ok(()),
    }
}
