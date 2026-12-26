use std::collections::BTreeSet;

use acloud_api::{StoreConnectionView, StoreOfferView, StorePermission, StorePermissionView};
use acloud_core::Cloud;
use acloud_core::iam::By;
use acloud_core::plugins::{self, ComponentError, DEFAULT_COMPONENT_SCOPE, InstalledPlugin};
use acloud_plugins::PluginManifest;
use acloud_rights::{is_known_capability, is_port_capability};

use crate::config::kept_ports;

use super::catalog::{Offered, manifest_of};
use super::connections::{Connected, Wiring, connect};
use super::events;
use super::package::Package;
use super::turned_off;
use super::views::{declared, described, explain};

const REACHES_OUT: [&str; 5] = [
    "http",
    "acloud:platform/http-client",
    "outbound-any",
    "outbound",
    "lookups",
];

pub(crate) async fn offer(
    by: &By<'_>,
    cloud: &Cloud,
    offered: &Offered,
    package: &Package,
    (installed, language): (Option<&InstalledPlugin>, &str),
) -> Result<StoreOfferView, acloud_base::Error> {
    let before = installed.and_then(manifest_of).map(|m| declared(&m));
    let mut permissions = described(declared(&package.manifest), language);
    mark_new(&mut permissions, before.as_ref());
    explain(&mut permissions, &package.manifest, language);
    let refused =
        acloud_rights::refusals(&mut *cloud.connection().await?, DEFAULT_COMPONENT_SCOPE).await?;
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
    let shown = (installed.is_some(), language);
    let heard = events::offered(by, cloud, package, registry, shown).await?;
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
    let is_sending_personal_data = is_reaching_out(&package.manifest, &permissions)
        && connections
            .iter()
            .chain(choices.iter().flat_map(|choice| &choice.candidates))
            .any(|view| sees_personal_data(&package.manifest.id, view));
    let standing =
        plugins::standing(&mut *cloud.connection().await?, DEFAULT_COMPONENT_SCOPE).await?;
    Ok(StoreOfferView {
        registry_id: offered.registry.id.clone(),
        sha256: offered.entry.sha256.clone(),
        revision: standing.revision,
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
) -> Result<Option<String>, acloud_base::Error> {
    let ports = permissions
        .iter()
        .filter(|view| !view.is_turned_off && is_port_capability(&view.permission.capability))
        .filter_map(|view| view.permission.resource.as_deref());
    for port in ports {
        if port.parse().is_ok_and(|port| kept_ports().contains(&port)) {
            let taken = ComponentError::PortTaken {
                port: port.to_owned(),
                app: "a.cloud".to_owned(),
            };
            return Ok(Some(taken.to_string()));
        }
        let holder =
            acloud_rights::port_holder(&mut *cloud.connection().await?, port, plugin).await?;
        if let Some(holder) = holder {
            let taken = ComponentError::PortTaken {
                port: port.to_owned(),
                app: events::name_of(cloud, &holder.app, None, language).await?,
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
) -> Result<Connected, acloud_base::Error> {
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
        .map_err(|error| acloud_base::Error::invalid("manifest", error.to_string()))?;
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

fn is_reaching_out(manifest: &PluginManifest, permissions: &[StorePermissionView]) -> bool {
    let is_way_out =
        |capability: &str| is_port_capability(capability) || REACHES_OUT.contains(&capability);
    !manifest.servers.is_empty()
        || permissions
            .iter()
            .any(|view| !view.is_turned_off && is_way_out(&view.permission.capability))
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
    manifest: &PluginManifest,
) -> Result<Option<String>, acloud_base::Error> {
    if !plugins::trusts(&mut *cloud.connection().await?, authority).await? {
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

#[cfg(test)]
mod tests {
    use acloud_plugins::PluginManifest;
    use serde_json::{Value, json};

    use super::{declared, described, is_reaching_out};

    fn reaches_out(section: &str, value: Value) -> bool {
        let mut manifest = json!({
            "id": "mail", "name": "Mail", "version": "1.0.0",
            "runtime": "component", "entry": "mail.wasm",
        });
        manifest[section] = value;
        let manifest: PluginManifest = serde_json::from_value(manifest).expect("manifest");
        let permissions = described(declared(&manifest), "en");
        is_reaching_out(&manifest, &permissions)
    }

    #[test]
    fn every_way_out_of_the_server_counts() {
        let why = json!({"en": "Mail"});
        let ways = [
            (
                "connects",
                json!({"out": {"ports": [25], "hosts": "any", "why": why}}),
            ),
            (
                "connects",
                json!({"out": {"ports": [25], "hosts": ["mx.example.org"], "why": why}}),
            ),
            ("lookups", json!({"why": why})),
            (
                "ports",
                json!([{"name": "mail", "port": 993, "encryption": "always"}]),
            ),
            (
                "ports",
                json!([{"name": "mail", "port": 25, "encryption": "later"}]),
            ),
            ("servers", json!({"upstream": {"why": why}})),
        ];
        for (section, value) in ways {
            assert!(reaches_out(section, value.clone()), "{section} {value}");
        }
    }

    #[test]
    fn an_app_that_stays_inside_reaches_nothing() {
        assert!(!reaches_out("description", json!("Notes")));
    }
}
