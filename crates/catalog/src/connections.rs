use std::collections::BTreeSet;

use acloud_api::{AppVersionFault, ComponentEdgeView, StoreChoiceView, StoreConnectionView};
use acloud_apps::{
    BoundEdge, ComponentImport, InstalledComponent, component_interface_offers, shown_name_in,
};
use serde_json::Value;

use super::meaning::{Meaning, Partner, asks_for_more, meaning, provided};
use super::standing::Standing;
use super::turned_off;

pub(crate) struct Wiring<'a> {
    pub(crate) plugin: &'a str,
    pub(crate) digest: &'a str,
    pub(crate) imports: &'a [ComponentImport],
    pub(crate) exports: &'a [String],
    pub(crate) manifest: &'a Value,
    pub(crate) language: &'a str,
}

pub(crate) struct Gap {
    pub(crate) fault: AppVersionFault,
    pub(crate) apps: Vec<String>,
    pub(crate) reason: String,
}

#[derive(Default)]
pub(crate) struct Connected {
    pub(crate) connections: Vec<StoreConnectionView>,
    pub(crate) choices: Vec<StoreChoiceView>,
    pub(crate) missing: Option<Gap>,
}

impl Connected {
    pub(crate) fn unresolved(self) -> Option<Gap> {
        let mut choices = self.choices.into_iter();
        self.missing
            .or_else(|| choices.find(|choice| choice.required).map(ambiguous))
    }
}

fn ambiguous(choice: StoreChoiceView) -> Gap {
    let candidates = choice.candidates.into_iter();
    let apps: Vec<String> = candidates.map(|view| view.name).collect();
    Gap {
        fault: AppVersionFault::SeveralApps,
        reason: format!(
            "several apps provide {}: {}",
            choice.interface,
            apps.join(", ")
        ),
        apps,
    }
}

pub(crate) fn connect(standing: &Standing, wiring: &Wiring<'_>) -> Connected {
    let edges = &standing.edges;
    let members: Vec<&InstalledComponent> = standing
        .active()
        .filter(|row| row.plugin != wiring.plugin)
        .collect();
    let before = standing.active().find(|row| row.plugin == wiring.plugin);
    let is_installed = standing
        .members
        .iter()
        .any(|member| member.plugin == wiring.plugin);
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
            standing,
            is_installed,
        );
    }
    for edge in edges.iter().filter(|edge| edge.provider == wiring.plugin) {
        wire_consumer(&mut connected, wiring, edge, &members, before);
    }
    for member in &members {
        wire_waiting(&mut connected, wiring, member, edges, is_installed);
    }
    turned_off::mark_connections(&standing.refused, &mut connected);
    connected
}

fn wire_import(
    connected: &mut Connected,
    wiring: &Wiring<'_>,
    import: &ComponentImport,
    members: &[&InstalledComponent],
    standing: &Standing,
    is_installed: bool,
) {
    let previous = standing
        .edges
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
    let connect = |(provider, export): (&InstalledComponent, &String)| {
        let is_new = is_installed && !previously(provider);
        to_provider(wiring, import, (provider, export), is_new)
    };
    match chosen {
        Some(found) => connected.connections.push(connect(found)),
        None if providers.len() > 1 => connected.choices.push(StoreChoiceView {
            interface: import.interface.clone(),
            required: import.required,
            candidates: providers.into_iter().map(connect).collect(),
        }),
        None if import.required => {
            connected.missing = Some(unprovided(&import.interface, &off, (standing, wiring)));
        }
        None => {}
    }
}

fn to_provider(
    wiring: &Wiring<'_>,
    import: &ComponentImport,
    (provider, export): (&InstalledComponent, &String),
    is_new: bool,
) -> StoreConnectionView {
    let name = name_of(&provider.manifest, &provider.plugin, wiring.language);
    let described = provided(&provider.manifest, &import.interface);
    let partner = Partner::Provider(&name);
    let said = meaning(described.as_ref(), partner, wiring.language);
    let edge = ComponentEdgeView {
        consumer: wiring.plugin.to_owned(),
        consumer_digest: wiring.digest.to_owned(),
        interface: import.interface.clone(),
        provider: provider.plugin.clone(),
        provider_digest: provider.digest.clone(),
        export: export.clone(),
        required: import.required,
    };
    view(name, said, is_new, edge)
}

fn view(name: String, said: Meaning, is_new: bool, edge: ComponentEdgeView) -> StoreConnectionView {
    StoreConnectionView {
        name,
        title: said.title,
        hint: said.hint,
        is_changing: said.is_changing,
        is_personal: said.is_personal,
        edge,
        is_new,
        is_turned_off: false,
    }
}

fn unprovided(
    interface: &str,
    off: &[(&InstalledComponent, &String)],
    (standing, wiring): (&Standing, &Wiring<'_>),
) -> Gap {
    let names = |rows: &mut dyn Iterator<Item = &InstalledComponent>| -> Vec<String> {
        let names = rows.map(|row| name_of(&row.manifest, &row.plugin, wiring.language));
        names.collect::<BTreeSet<_>>().into_iter().collect()
    };
    let gap = |apps, reason| Gap {
        fault: AppVersionFault::NeedsApp,
        apps,
        reason,
    };
    if off.is_empty() {
        let mut in_another_version = standing.releases.iter().filter(|row| {
            row.plugin != wiring.plugin && offering(&row.exports, interface).is_some()
        });
        let reason = format!("no installed app provides {interface}");
        return gap(names(&mut in_another_version), reason);
    }
    let apps = names(&mut off.iter().map(|(member, _)| *member));
    let reason = format!(
        "{interface} is provided only by an app that is switched off: {}",
        apps.join(", ")
    );
    gap(apps, reason)
}

fn wire_consumer(
    connected: &mut Connected,
    wiring: &Wiring<'_>,
    edge: &BoundEdge,
    members: &[&InstalledComponent],
    before: Option<&InstalledComponent>,
) {
    let consumer = members.iter().find(|member| member.plugin == edge.consumer);
    let name = consumer.map_or_else(
        || edge.consumer.clone(),
        |member| name_of(&member.manifest, &member.plugin, wiring.language),
    );
    let Some(export) = offering(wiring.exports, &edge.interface) else {
        if edge.required {
            connected.missing = Some(Gap {
                fault: AppVersionFault::StillNeeded,
                reason: format!("{name} still needs {}", edge.interface),
                apps: vec![name],
            });
        }
        return;
    };
    let now = provided(wiring.manifest, &edge.interface);
    let earlier = before.and_then(|row| provided(&row.manifest, &edge.interface));
    let said = meaning(now.as_ref(), Partner::Consumer(&name), wiring.language);
    let is_new = asks_for_more(earlier.as_ref(), now.as_ref());
    let edge = ComponentEdgeView {
        consumer: edge.consumer.clone(),
        consumer_digest: edge.consumer_digest.clone(),
        interface: edge.interface.clone(),
        provider: wiring.plugin.to_owned(),
        provider_digest: wiring.digest.to_owned(),
        export: export.clone(),
        required: edge.required,
    };
    connected.connections.push(view(name, said, is_new, edge));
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
        let name = name_of(&member.manifest, &member.plugin, wiring.language);
        let described = provided(wiring.manifest, &import.interface);
        let partner = Partner::Consumer(&name);
        let said = meaning(described.as_ref(), partner, wiring.language);
        let edge = ComponentEdgeView {
            consumer: member.plugin.clone(),
            consumer_digest: member.digest.clone(),
            interface: import.interface.clone(),
            provider: wiring.plugin.to_owned(),
            provider_digest: wiring.digest.to_owned(),
            export: export.clone(),
            required: false,
        };
        connected
            .connections
            .push(view(name, said, is_installed, edge));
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

pub(crate) fn offering<'a>(exports: &'a [String], interface: &str) -> Option<&'a String> {
    exports
        .iter()
        .find(|export| component_interface_offers(interface, export))
}

fn name_of(manifest: &Value, fallback: &str, language: &str) -> String {
    shown_name_in(manifest, language)
        .unwrap_or(fallback)
        .to_owned()
}
