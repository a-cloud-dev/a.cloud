use std::collections::{BTreeMap, BTreeSet};

use acloud_api::{StorePermission, StorePermissionView};
use acloud_plugins::served::SERVE_CAPABILITY;
use acloud_plugins::{PluginManifest, PortEncryption, PortSection};
use acloud_rights::FREE_INTERFACES;
use acloud_rights::{capability_sentence, port_capability};

use super::catalog::App;
use super::outgoing::{self, outgoing_permissions};
use super::standing::Standing;
use super::turned_off;

pub fn installed_permissions(
    standing: &Standing,
    app: &App,
    language: &str,
) -> Vec<StorePermissionView> {
    let manifest = app.manifest();
    let asked = manifest.as_ref().map_or_else(
        || app.permissions(),
        |found| declared(found).into_iter().collect(),
    );
    let mut permissions = described(asked, language);
    turned_off::mark(&standing.refused, &app.id, &mut permissions);
    if let Some(manifest) = manifest {
        explain(&mut permissions, &manifest, language);
    }
    permissions
}

pub(crate) fn declared(manifest: &PluginManifest) -> BTreeSet<StorePermission> {
    let signing = manifest.signing.iter().map(|(name, key)| StorePermission {
        capability: signing_capability(key.kind.is_some()).to_owned(),
        resource: Some(name.clone()),
    });
    let served = manifest.serves.iter().map(|serve| StorePermission {
        capability: SERVE_CAPABILITY.to_owned(),
        resource: Some(serve.path.clone()),
    });
    let mut all = permissions_of(
        &manifest.capabilities.scopes,
        &manifest.capabilities.http,
        &manifest.ports,
    );
    let read = manifest.reads_all.iter().flat_map(|section| {
        section.kinds.iter().map(|kind| StorePermission {
            capability: READ_ALL_CAPABILITY.to_owned(),
            resource: Some(kind.clone()),
        })
    });
    all.extend(signing);
    all.extend(served);
    all.extend(read);
    all.extend(outgoing_permissions(
        &manifest.connects,
        manifest.lookups.as_ref(),
    ));
    all
}

const READ_ALL_CAPABILITY: &str = "read-all";

pub const fn signing_capability(is_own: bool) -> &'static str {
    if is_own { "own-signing" } else { "signing" }
}

pub(crate) fn explain(
    views: &mut [StorePermissionView],
    manifest: &PluginManifest,
    language: &str,
) {
    for view in views {
        let why = reason(manifest, &view.permission);
        if let Some(why) = why.and_then(|said| said.get(language).or_else(|| said.get("en"))) {
            let says = if language == "de" {
                "Die App schreibt"
            } else {
                "The app says"
            };
            view.hint = format!("{}. {says}: {why}", view.hint);
        }
    }
}

fn reason<'a>(
    manifest: &'a PluginManifest,
    permission: &StorePermission,
) -> Option<&'a BTreeMap<String, String>> {
    if permission.capability == READ_ALL_CAPABILITY {
        let kind = permission.resource.as_ref()?;
        let section = manifest
            .reads_all
            .iter()
            .find(|section| section.kinds.contains(kind));
        return section.map(|section| &section.why);
    }
    if [signing_capability(false), signing_capability(true)]
        .contains(&permission.capability.as_str())
    {
        let name = permission.resource.as_deref().unwrap_or_default();
        return manifest.signing.get(name).map(|section| &section.why);
    }
    outgoing::reason(&manifest.connects, manifest.lookups.as_ref(), permission)
}

pub(crate) fn permissions_of(
    scopes: &[String],
    hosts: &[String],
    ports: &[PortSection],
) -> BTreeSet<StorePermission> {
    let asked = scopes
        .iter()
        .filter(|scope| !FREE_INTERFACES.contains(&scope.as_str()));
    let scopes = asked.map(|scope| StorePermission {
        capability: scope.clone(),
        resource: None,
    });
    let hosts = hosts.iter().map(|host| StorePermission {
        capability: "http".to_owned(),
        resource: Some(host.clone()),
    });
    let ports = ports.iter().map(|port| StorePermission {
        capability: port_capability(port.encryption == PortEncryption::Always).to_owned(),
        resource: Some(port.port.to_string()),
    });
    scopes.chain(hosts).chain(ports).collect()
}

pub(crate) fn described(
    permissions: impl IntoIterator<Item = StorePermission>,
    language: &str,
) -> Vec<StorePermissionView> {
    permissions
        .into_iter()
        .map(|permission| {
            let said = capability_sentence(
                &permission.capability,
                permission.resource.as_deref(),
                language,
            );
            StorePermissionView {
                permission,
                title: said.title,
                hint: said.hint,
                is_new: false,
                is_turned_off: false,
            }
        })
        .collect()
}
