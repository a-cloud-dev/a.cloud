use std::collections::BTreeSet;

use acloud_api::{
    ComponentEdgeView, StoreChoiceView, StoreConnectionView, StoreOfferView, StorePermission,
    StorePermissionView,
};
use acloud_core::Cloud;
use acloud_core::plugins::{
    BoundEdge, ComponentImport, DEFAULT_COMPONENT_SCOPE, InstalledComponent, InstalledPlugin,
    component_interface_offers, is_known_capability,
};
use serde_json::Value;

use super::catalog::{Offered, manifest_of};
use super::events;
use super::package::Package;
use super::turned_off;
use super::views::{declared, described, explain};

pub(crate) struct Wiring<'a> {
    pub(crate) plugin: &'a str,
    pub(crate) digest: &'a str,
    pub(crate) imports: &'a [ComponentImport],
    pub(crate) exports: &'a [String],
}

pub(crate) struct Connected {
    pub(crate) connections: Vec<StoreConnectionView>,
    pub(crate) choices: Vec<StoreChoiceView>,
    pub(crate) missing: Option<String>,
}

impl Connected {
    pub(crate) fn unresolved(&self) -> Option<String> {
        self.missing.clone().or_else(|| {
            self.choices
                .iter()
                .find(|choice| choice.required)
                .map(|choice| {
                    let names: Vec<&str> = choice
                        .candidates
                        .iter()
                        .map(|view| view.name.as_str())
                        .collect();
                    format!(
                        "several apps provide {}: {}",
                        choice.interface,
                        names.join(", ")
                    )
                })
        })
    }
}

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
    let mut connections = Vec::new();
    let mut choices = Vec::new();
    let mut blocked = refusal(cloud, &component.authority, &package.manifest).await?;
    match &component.interfaces {
        Ok((imports, exports)) => {
            let wiring = Wiring {
                plugin: &package.manifest.id,
                digest: &component.digest,
                imports,
                exports,
            };
            let found = connect(cloud, &wiring).await?;
            connections = found.connections;
            choices = found.choices;
            blocked = blocked.or(found.missing);
        }
        Err(reason) => blocked = Some(reason.clone()),
    }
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
        turns_on: installed.is_some_and(|record| !record.enabled),
        blocked,
    })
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

pub(crate) async fn connect(
    cloud: &Cloud,
    wiring: &Wiring<'_>,
) -> Result<Connected, acloud_core::Error> {
    let inventory = cloud.plugins.component_inventory().await?;
    let graph = cloud
        .plugins
        .active_component_generation(DEFAULT_COMPONENT_SCOPE)
        .await?
        .map(|active| active.graph);
    let (order, edges) = graph.map_or_else(Default::default, |g| (g.order, g.edges));
    let members: Vec<&InstalledComponent> = order
        .iter()
        .filter(|member| member.plugin != wiring.plugin)
        .filter_map(|member| {
            inventory
                .iter()
                .find(|row| row.plugin == member.plugin && row.digest == member.digest)
        })
        .collect();
    let is_installed = order.iter().any(|member| member.plugin == wiring.plugin);
    let refused = cloud
        .plugins
        .component_refusals(DEFAULT_COMPONENT_SCOPE)
        .await?;
    let mut connected = Connected {
        connections: Vec::new(),
        choices: Vec::new(),
        missing: None,
    };
    for import in wiring.imports {
        wire_import(
            &mut connected,
            wiring,
            import,
            &members,
            &edges,
            is_installed,
        );
    }
    for edge in edges.iter().filter(|edge| edge.provider == wiring.plugin) {
        wire_consumer(&mut connected, wiring, edge, &members);
    }
    for member in &members {
        wire_waiting(&mut connected, wiring, member, &edges, is_installed);
    }
    turned_off::mark_connections(&refused, &mut connected);
    Ok(connected)
}

fn wire_import(
    connected: &mut Connected,
    wiring: &Wiring<'_>,
    import: &ComponentImport,
    members: &[&InstalledComponent],
    edges: &[BoundEdge],
    is_installed: bool,
) {
    let previous = edges
        .iter()
        .find(|edge| edge.consumer == wiring.plugin && edge.interface == import.interface);
    let previously =
        |member: &InstalledComponent| previous.is_some_and(|edge| edge.provider == member.plugin);
    let offered = members.iter().filter_map(|member| {
        offering(&member.exports, &import.interface).map(|export| (*member, export))
    });
    let (providers, off): (Vec<_>, Vec<_>) =
        offered.partition(|(member, _)| member.is_enabled || previously(member));
    let chosen = match providers.as_slice() {
        [only] => Some(*only),
        many => many.iter().find(|(member, _)| previously(member)).copied(),
    };
    let connect = |(provider, export): (&InstalledComponent, &String)| StoreConnectionView {
        name: name_of(&provider.manifest, &provider.plugin),
        is_new: is_installed && !previously(provider),
        is_turned_off: false,
        edge: ComponentEdgeView {
            consumer: wiring.plugin.to_owned(),
            consumer_digest: wiring.digest.to_owned(),
            interface: import.interface.clone(),
            provider: provider.plugin.clone(),
            provider_digest: provider.digest.clone(),
            export: export.clone(),
            required: import.required,
        },
    };
    match chosen {
        Some(found) => connected.connections.push(connect(found)),
        None if providers.len() > 1 => connected.choices.push(StoreChoiceView {
            interface: import.interface.clone(),
            required: import.required,
            candidates: providers.into_iter().map(connect).collect(),
        }),
        None if import.required => {
            connected.missing = Some(unprovided(&import.interface, &off));
        }
        None => {}
    }
}

fn unprovided(interface: &str, off: &[(&InstalledComponent, &String)]) -> String {
    if off.is_empty() {
        return format!("no installed app provides {interface}");
    }
    let names: Vec<String> = off
        .iter()
        .map(|(member, _)| name_of(&member.manifest, &member.plugin))
        .collect();
    format!(
        "{interface} is provided only by an app that is switched off: {}",
        names.join(", ")
    )
}

fn wire_consumer(
    connected: &mut Connected,
    wiring: &Wiring<'_>,
    edge: &BoundEdge,
    members: &[&InstalledComponent],
) {
    let consumer = members.iter().find(|member| member.plugin == edge.consumer);
    let name = consumer.map_or_else(
        || edge.consumer.clone(),
        |member| name_of(&member.manifest, &member.plugin),
    );
    let Some(export) = offering(wiring.exports, &edge.interface) else {
        if edge.required {
            connected.missing = Some(format!("{name} still needs {}", edge.interface));
        }
        return;
    };
    connected.connections.push(StoreConnectionView {
        name,
        is_new: false,
        is_turned_off: false,
        edge: ComponentEdgeView {
            consumer: edge.consumer.clone(),
            consumer_digest: edge.consumer_digest.clone(),
            interface: edge.interface.clone(),
            provider: wiring.plugin.to_owned(),
            provider_digest: wiring.digest.to_owned(),
            export: export.clone(),
            required: edge.required,
        },
    });
}

fn wire_waiting(
    connected: &mut Connected,
    wiring: &Wiring<'_>,
    member: &InstalledComponent,
    edges: &[BoundEdge],
    is_installed: bool,
) {
    if depends_on(connected, wiring.plugin, edges, &member.plugin) {
        return;
    }
    let is_bound = |interface: &str| {
        edges
            .iter()
            .any(|edge| edge.consumer == member.plugin && edge.interface == interface)
    };
    let waiting = member
        .imports
        .iter()
        .filter(|import| !import.required && !is_bound(&import.interface))
        .filter_map(|import| Some((import, offering(wiring.exports, &import.interface)?)));
    for (import, export) in waiting {
        connected.connections.push(StoreConnectionView {
            name: name_of(&member.manifest, &member.plugin),
            is_new: is_installed,
            is_turned_off: false,
            edge: ComponentEdgeView {
                consumer: member.plugin.clone(),
                consumer_digest: member.digest.clone(),
                interface: import.interface.clone(),
                provider: wiring.plugin.to_owned(),
                provider_digest: wiring.digest.to_owned(),
                export: export.clone(),
                required: false,
            },
        });
    }
}

fn depends_on(connected: &Connected, plugin: &str, edges: &[BoundEdge], other: &str) -> bool {
    let mut next: Vec<&str> = connected
        .connections
        .iter()
        .filter(|view| view.edge.consumer == plugin)
        .map(|view| view.edge.provider.as_str())
        .collect();
    let mut seen = BTreeSet::new();
    while let Some(found) = next.pop() {
        if found == other {
            return true;
        }
        if seen.insert(found) {
            let further = edges.iter().filter(|edge| edge.consumer == found);
            next.extend(further.map(|edge| edge.provider.as_str()));
        }
    }
    false
}

fn offering<'a>(exports: &'a [String], interface: &str) -> Option<&'a String> {
    exports
        .iter()
        .find(|export| component_interface_offers(interface, export))
}

fn name_of(manifest: &Value, fallback: &str) -> String {
    manifest
        .get("name")
        .and_then(Value::as_str)
        .unwrap_or(fallback)
        .to_owned()
}
