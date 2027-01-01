use std::collections::{BTreeMap, BTreeSet};

use acloud_api::{StoreConnectionView, StoreOfferView, StorePermission, StorePermissionView};
use acloud_apps::{ComponentError, DEFAULT_COMPONENT_SCOPE};
use acloud_base::{Refused, Tx};
use acloud_people::By;
use acloud_plugins::offers::is_beyond;
use acloud_plugins::{BeginsSection, PluginManifest, Taken};
use acloud_rights::{is_known_capability, is_port_capability};

use super::At;
use super::catalog::manifest_of;
use super::choice::Offered;
use super::connections::{Connected, Wiring, connect};
use super::events;
use super::package::Package;
use super::permissions::{declared, described, explain};
use super::standing::Standing;
use super::turned_off;

const REACHES_OUT: [&str; 5] = [
    "http",
    "acloud:platform/http-client",
    "outbound-any",
    "outbound",
    "lookups",
];

pub async fn unavailable(
    at: &At<'_>,
    offered: &Offered,
    reason: String,
) -> Result<StoreOfferView, acloud_base::Error> {
    let mut c = at.db.connection().await?;
    let standing = acloud_apps::standing(&mut c, DEFAULT_COMPONENT_SCOPE).await?;
    Ok(StoreOfferView {
        registry_id: offered.registry.id.clone(),
        sha256: offered.entry.sha256.clone(),
        revision: standing.revision,
        permissions: Vec::new(),
        connections: Vec::new(),
        subscriptions: Vec::new(),
        choices: Vec::new(),
        is_asking_for_more: false,
        is_sending_personal_data: false,
        is_newly_taking_copies: false,
        turns_on: false,
        blocked: Some(reason),
        refused: None,
    })
}

fn coded(refused: Refused) -> BTreeMap<String, String> {
    let code = ("management".to_owned(), refused.code.to_owned());
    let parts = refused.parts.into_iter();
    let parts = parts.map(|(part, value)| (part.to_owned(), value));
    std::iter::once(code).chain(parts).collect()
}

struct Asked {
    permissions: Vec<StorePermissionView>,
    wired: Connected,
    blocked: Option<String>,
}

pub async fn offer(
    at: &At<'_>,
    by: &By<'_>,
    offered: &Offered,
    package: &Package,
    language: &str,
) -> Result<StoreOfferView, acloud_base::Error> {
    let mut snapshot = at.db.snapshot().await?;
    let standing = Standing::read(&mut snapshot).await?;
    let asked = asked(
        (&mut snapshot, &at.kept_ports),
        &standing,
        package,
        language,
    )
    .await?;
    drop(snapshot);
    let registry = offered.registry.id.as_str();
    let heard = events::offered(by, at.db, package, registry, (&standing, language)).await?;
    let installed = standing.app(&package.manifest.id);
    let Connected {
        connections,
        choices,
        ..
    } = asked.wired;
    let permissions = asked.permissions;
    let heard_refused = heard.blocked.as_ref().and_then(ComponentError::refused);
    let refused = heard_refused.filter(|_| asked.blocked.is_none());
    let is_newly_taking_copies = installed
        .and_then(manifest_of)
        .is_some_and(|before| takes_copies(&package.manifest) && !takes_copies(&before));
    let is_asking_for_more = is_newly_taking_copies
        || permissions.iter().any(|view| view.is_new)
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
        is_newly_taking_copies,
        turns_on: installed.is_some_and(|record| !record.enabled),
        blocked: asked
            .blocked
            .or(heard.blocked.map(|error| error.to_string())),
        refused: refused.map(coded),
    })
}

async fn asked(
    (snapshot, kept): (&mut Tx, &[u16]),
    standing: &Standing,
    package: &Package,
    language: &str,
) -> Result<Asked, acloud_base::Error> {
    let manifest = &package.manifest;
    let before = standing.app(&manifest.id).and_then(manifest_of);
    let before = before.map(|found| declared(&found));
    let mut permissions = described(declared(manifest), language);
    mark_new(&mut permissions, before.as_ref());
    explain(&mut permissions, manifest, language);
    turned_off::mark(&standing.refused, &manifest.id, &mut permissions);
    permissions.sort_by_key(|view| !view.is_new);
    let unreadable = package.component.interfaces.as_ref().err().cloned();
    let mut wired = wired(standing, package, language)?;
    let lacking = wired.missing.take().map(|gap| gap.reason);
    wired.connections.sort_by_key(|view| !view.is_new);
    let taken = taken_port(
        (snapshot, kept),
        (standing, language),
        &manifest.id,
        &permissions,
    )
    .await?;
    let refused = refusal(snapshot, &package.component.authority, manifest).await?;
    Ok(Asked {
        permissions,
        blocked: too_new(manifest)
            .or(refused)
            .or(unreadable)
            .or(lacking)
            .or(taken),
        wired,
    })
}

fn too_new(manifest: &PluginManifest) -> Option<String> {
    let needed = &manifest.min_acloud;
    is_beyond(needed).then(|| format!("it needs a.cloud {needed}, update a.cloud first"))
}

async fn taken_port(
    (snapshot, kept): (&mut Tx, &[u16]),
    (standing, language): (&Standing, &str),
    plugin: &str,
    permissions: &[StorePermissionView],
) -> Result<Option<String>, acloud_base::Error> {
    let ports = permissions
        .iter()
        .filter(|view| !view.is_turned_off && is_port_capability(&view.permission.capability))
        .filter_map(|view| view.permission.resource.as_deref());
    for port in ports {
        let app = if port.parse().is_ok_and(|port| kept.contains(&port)) {
            Some("a.cloud".to_owned())
        } else {
            acloud_rights::port_holder(snapshot.conn().await?, port, plugin)
                .await?
                .map(|holder| standing.name_of(&holder.app, None, language))
        };
        if let Some(app) = app {
            let port = port.to_owned();
            return Ok(Some(ComponentError::PortTaken { port, app }.to_string()));
        }
    }
    Ok(None)
}

fn wired(
    standing: &Standing,
    package: &Package,
    language: &str,
) -> Result<Connected, acloud_base::Error> {
    let component = &package.component;
    let Ok((imports, exports)) = &component.interfaces else {
        return Ok(Connected::default());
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
    Ok(connect(standing, &wiring))
}

fn is_reaching_out(manifest: &PluginManifest, permissions: &[StorePermissionView]) -> bool {
    let is_way_out =
        |capability: &str| is_port_capability(capability) || REACHES_OUT.contains(&capability);
    !manifest.servers.is_empty()
        || permissions
            .iter()
            .any(|view| !view.is_turned_off && is_way_out(&view.permission.capability))
}

fn takes_copies(manifest: &PluginManifest) -> bool {
    let fields = manifest.begins.iter().filter_map(BeginsSection::file_field);
    fields.into_iter().any(|(_, taken)| taken == Taken::Copies)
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
    snapshot: &mut Tx,
    authority: &str,
    manifest: &PluginManifest,
) -> Result<Option<String>, acloud_base::Error> {
    if !acloud_apps::trusts(snapshot.conn().await?, authority).await? {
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
