use std::collections::BTreeSet;

use acloud_api::{
    AdminAppVersionView, StorePermissionView, StoreRefusal, StoreRefusalKind,
    StoreSubscriptionView, StoreTurnedOff,
};
use acloud_plugins::unversioned;
use acloud_rights::Refusals;

use super::catalog::name_of;
use super::connections::Connected;
use super::standing::Standing;

pub(crate) fn mark(refused: &Refusals, plugin: &str, permissions: &mut [StorePermissionView]) {
    for view in permissions {
        let wanted = &view.permission;
        view.is_turned_off =
            refused.permission(plugin, &wanted.capability, wanted.resource.as_deref());
        view.is_new &= !view.is_turned_off;
    }
}

pub(crate) fn mark_connections(refused: &Refusals, connected: &mut Connected) {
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

pub(crate) fn listed(
    standing: &Standing,
    plugin: &str,
    permissions: &[StorePermissionView],
    subscriptions: &[StoreSubscriptionView],
    versions: &[AdminAppVersionView],
) -> Vec<StoreTurnedOff> {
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
    listed.extend(connections(standing, plugin, versions));
    listed
}

fn connections(
    standing: &Standing,
    plugin: &str,
    versions: &[AdminAppVersionView],
) -> Vec<StoreTurnedOff> {
    let current = versions.iter().find(|version| version.is_current);
    let Some(row) = current.and_then(|version| standing.release(plugin, &version.digest)) else {
        return Vec::new();
    };
    let imported: BTreeSet<&str> = row
        .imports
        .iter()
        .map(|import| unversioned(&import.interface))
        .collect();
    let refused = standing.refused.of(plugin);
    refused
        .filter(|found| found.kind == "connection" && imported.contains(found.subject.as_str()))
        .map(|found| {
            let provider = standing.app(&found.object).map(name_of);
            let name = provider.as_ref().unwrap_or(&found.object);
            let kind = StoreRefusalKind::Connection;
            entry(kind, &found.subject, &found.object, name)
        })
        .collect()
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
