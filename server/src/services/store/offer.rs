use std::collections::BTreeSet;

use acloud_api::{StoreConnectionView, StoreOfferView, StorePermission, StorePermissionView};
use acloud_core::Cloud;
use acloud_core::plugins::{
    ComponentError, DEFAULT_COMPONENT_SCOPE, InstalledPlugin, is_known_capability,
    is_port_capability,
};

use crate::config::own_ports;

use super::catalog::{Offered, manifest_of};
use super::connections::{Connected, Wiring, connect};
use super::events;
use super::package::Package;
use super::turned_off;
use super::views::{declared, described, explain};

const REACHES_OUT: [&str; 2] = ["http", "acloud:platform/http-client"];

pub(crate) async fn offer(
    cloud: &Cloud,
    offered: &Offered,
    package: &Package,
    installed: Option<&InstalledPlugin>,
    language: &str,
) -> Result<StoreOfferView, acloud_core::Error> {
    let before = installed.and_then(manifest_of).map(|m| declared(&m));
    let mut permissions = described(declared(&package.manifest), language);
    mark_new(&mut permissions, before.as_ref());
    explain(&mut permissions, &package.manifest, language);
    let refused = cloud
        .plugins
        .component_refusals(DEFAULT_COMPONENT_SCOPE)
        .await?;
    turned_off::mark(&refused, &package.manifest.id, &mut permissions);
    permissions.sort_by_key(|view| !view.is_new);
    let component = &package.component;
    let wired = wired(cloud, package, language).await?;
    let (mut connections, choices) = (wired.connections, wired.choices);
    let mut blocked = refusal(cloud, &component.authority, &package.manifest)
        .await?
        .or(wired.missing)
        .or(taken_port(cloud, &package.manifest.id, &permissions, language).await?);
    connections.sort_by_key(|view| !view.is_new);
    let registry = offered.registry.id.as_str();
    let heard = events::offered(cloud, package, registry, installed.is_some(), language).await?;
    blocked = blocked.or(heard.blocked);
    let is_asking_for_more = permissions.iter().any(|view| view.is_new)
        || connections.iter().any(|view| view.is_new)
        || heard
            .views
            .iter()
            .any(|view| view.is_new && view.is_available)
        || choices
            .iter()
            .any(|choice| choice.required && installed.is_some());
    let is_sending_personal_data = is_reaching_out(&permissions)
        && connections
            .iter()
            .chain(choices.iter().flat_map(|choice| &choice.candidates))
            .any(|view| sees_personal_data(&package.manifest.id, view));
    Ok(StoreOfferView {
        registry_id: offered.registry.id.clone(),
        sha256: offered.entry.sha256.clone(),
        revision: cloud
            .plugins
            .component_revision(DEFAULT_COMPONENT_SCOPE)
            .await?,
        permissions,
        connections,
        choices,
        subscriptions: heard.views,
        is_asking_for_more,
        is_sending_personal_data,
        turns_on: installed.is_some_and(|record| !record.enabled),
        blocked,
    })
}

async fn taken_port(
    cloud: &Cloud,
    plugin: &str,
    permissions: &[StorePermissionView],
    language: &str,
) -> Result<Option<String>, acloud_core::Error> {
    let ports = permissions
        .iter()
        .filter(|view| !view.is_turned_off && is_port_capability(&view.permission.capability))
        .filter_map(|view| view.permission.resource.as_deref());
    for port in ports {
        if port.parse().is_ok_and(|port| own_ports().contains(&port)) {
            let taken = ComponentError::PortTaken {
                port: port.to_owned(),
                app: "a.cloud".to_owned(),
            };
            return Ok(Some(taken.to_string()));
        }
        if let Some(holder) = cloud.plugins.component_port_holder(port, plugin).await? {
            let taken = ComponentError::PortTaken {
                port: port.to_owned(),
                app: events::name_of(cloud, &holder, None, language).await?,
            };
            return Ok(Some(taken.to_string()));
        }
    }
    Ok(None)
}

async fn wired(
    cloud: &Cloud,
    package: &Package,
    language: &str,
) -> Result<Connected, acloud_core::Error> {
    let component = &package.component;
    let (imports, exports) = match &component.interfaces {
        Ok(found) => found,
        Err(reason) => {
            return Ok(Connected {
                missing: Some(reason.clone()),
                ..Connected::default()
            });
        }
    };
    let manifest = serde_json::to_value(&package.manifest)
        .map_err(|error| acloud_core::Error::invalid("manifest", error.to_string()))?;
    let wiring = Wiring {
        plugin: &package.manifest.id,
        digest: &component.digest,
        imports,
        exports,
        manifest: &manifest,
        language,
    };
    connect(cloud, &wiring).await
}

fn is_reaching_out(permissions: &[StorePermissionView]) -> bool {
    permissions.iter().any(|view| {
        !view.is_turned_off && REACHES_OUT.contains(&view.permission.capability.as_str())
    })
}

fn sees_personal_data(plugin: &str, view: &StoreConnectionView) -> bool {
    view.is_personal && !view.is_turned_off && view.edge.consumer == plugin
}

fn mark_new(views: &mut [StorePermissionView], before: Option<&BTreeSet<StorePermission>>) {
    for view in views {
        view.is_new = before.is_some_and(|had| !had.contains(&view.permission));
    }
}

async fn refusal(
    cloud: &Cloud,
    authority: &str,
    manifest: &acloud_plugins::PluginManifest,
) -> Result<Option<String>, acloud_core::Error> {
    if !cloud
        .plugins
        .is_component_authority_trusted(authority)
        .await?
    {
        return Ok(Some("the publisher is not trusted yet".to_owned()));
    }
    Ok(declared(manifest)
        .into_iter()
        .find(|wanted| !is_known_capability(&wanted.capability))
        .map(|unknown| {
            format!(
                "this server does not offer the permission {}",
                unknown.capability
            )
        }))
}
