use std::collections::BTreeSet;

use acloud_api::{
    AdminAppVersionView, StorePermissionView, StoreRefusal, StoreRefusalKind,
    StoreSubscriptionView, StoreTurnedOff,
};
use acloud_core::Cloud;
use acloud_core::plugins::{ComponentRefusals, DEFAULT_COMPONENT_SCOPE};

use super::catalog::manifest_of;
use super::offer::Connected;

pub(crate) fn mark(
    refused: &ComponentRefusals,
    plugin: &str,
    permissions: &mut [StorePermissionView],
) {
    for view in permissions {
        let wanted = &view.permission;
        view.is_turned_off =
            refused.permission(plugin, &wanted.capability, wanted.resource.as_deref());
        view.is_new &= !view.is_turned_off;
    }
}

pub(crate) fn mark_connections(refused: &ComponentRefusals, connected: &mut Connected) {
    let choices = connected
        .choices
        .iter_mut()
        .flat_map(|choice| choice.candidates.iter_mut());
    for view in connected.connections.iter_mut().chain(choices) {
        let edge = &view.edge;
        view.is_turned_off = refused.connection(&edge.consumer, &edge.interface, &edge.provider);
        view.is_new &= !view.is_turned_off;
    }
}

pub(crate) async fn listed(
    cloud: &Cloud,
    plugin: &str,
    permissions: &[StorePermissionView],
    subscriptions: &[StoreSubscriptionView],
    versions: &[AdminAppVersionView],
) -> Result<Vec<StoreTurnedOff>, acloud_base::Error> {
    let permissions = permissions
        .iter()
        .filter(|view| view.is_turned_off)
        .map(|view| {
            let wanted = &view.permission;
            let resource = wanted.resource.as_deref().unwrap_or_default();
            entry(
                StoreRefusalKind::Permission,
                &wanted.capability,
                resource,
                &view.title,
            )
        });
    let events = subscriptions
        .iter()
        .filter(|view| view.is_turned_off)
        .map(|view| {
            let one = &view.subscription;
            entry(StoreRefusalKind::Event, &one.name, &one.source, &view.title)
        });
    let mut listed: Vec<StoreTurnedOff> = permissions.chain(events).collect();
    listed.extend(connections(cloud, plugin, versions).await?);
    Ok(listed)
}

async fn connections(
    cloud: &Cloud,
    plugin: &str,
    versions: &[AdminAppVersionView],
) -> Result<Vec<StoreTurnedOff>, acloud_base::Error> {
    let Some(current) = versions.iter().find(|version| version.is_current) else {
        return Ok(Vec::new());
    };
    let rows = cloud.plugins.component_inventory().await?;
    let imported: BTreeSet<&str> = rows
        .iter()
        .filter(|row| row.plugin == plugin && row.digest == current.digest)
        .flat_map(|row| row.imports.iter())
        .map(|import| unversioned(&import.interface))
        .collect();
    let refused = cloud
        .plugins
        .component_refusals(DEFAULT_COMPONENT_SCOPE)
        .await?;
    let mut listed = Vec::new();
    for found in refused.of(plugin) {
        if found.kind != "connection" || !imported.contains(found.subject.as_str()) {
            continue;
        }
        let provider = cloud.plugins.get_plugin(&found.object).await?;
        let name = provider
            .as_ref()
            .and_then(manifest_of)
            .map_or_else(|| found.object.clone(), |manifest| manifest.name);
        listed.push(entry(
            StoreRefusalKind::Connection,
            &found.subject,
            &found.object,
            &name,
        ));
    }
    Ok(listed)
}

pub(crate) fn unversioned(interface: &str) -> &str {
    interface
        .split_once('@')
        .map_or(interface, |(name, _)| name)
}

fn entry(kind: StoreRefusalKind, subject: &str, object: &str, name: &str) -> StoreTurnedOff {
    StoreTurnedOff {
        refusal: StoreRefusal {
            kind,
            subject: subject.to_owned(),
            object: object.to_owned(),
        },
        name: name.to_owned(),
    }
}
