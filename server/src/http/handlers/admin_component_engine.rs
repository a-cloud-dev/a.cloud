use std::collections::BTreeMap;

use acloud_api::{
    ComponentApprovalView, ComponentArtifactView, ComponentBindingView, ComponentEngineView,
    ComponentGrantView, ComponentHistoryView, ComponentImportView, ComponentProviderView,
    ComponentRequestView, ComponentReviewView, ComponentRuntimeView, ComponentSourceView,
    ComponentVersionView,
};
use acloud_apps::{
    ArtifactRef, ComponentEdge, ComponentError, ComponentPlan, DEFAULT_COMPONENT_SCOPE,
    InstalledComponent, MAX_COMPONENT_NODES, PluginRegistry, Which, component_interface_offers,
    shown_name_in,
};
use acloud_catalog::{outgoing_permissions, signing_capability};
use acloud_core::Cloud;
use acloud_plugins::LookupsSection;
use acloud_rights::FREE_INTERFACES;
use acloud_rights::{is_known_capability, port_capability};
use serde_json::Value;

use crate::http::handlers::admin_component_views as views;
use crate::http::{Failure, Result};
use crate::services::component_runtime::{Engine, PendingMigration, RuntimeFailure};
use crate::support::by::Operator;

const KEY_HEX_LENGTH: usize = 64;

#[laravel::query]
pub(crate) struct StoreQuery {
    pub(crate) select: Option<String>,
}

pub(super) async fn build(
    cloud: &Cloud,
    runtime: &Engine,
    operator: &Operator,
    (select, language): (Option<&str>, &str),
) -> Result<ComponentEngineView> {
    let mut c = cloud.connection().await?;
    let inventory = acloud_apps::releases(&mut c).await?;
    let registries = acloud_apps::registries::list(&mut c).await?;
    let grants = acloud_apps::granted(&mut c, DEFAULT_COMPONENT_SCOPE).await?;
    let approvals = acloud_apps::approved(&mut c, DEFAULT_COMPONENT_SCOPE).await?;
    let trusted = acloud_apps::trusted(&mut c).await?;
    let authors = acloud_apps::authors::current_authors(&mut c).await?;
    let managed = acloud_apps::management::managed_from_sources(&mut c).await?;
    drop(c);
    let history = history(cloud).await?;
    let review = match select.filter(|select| !select.is_empty()) {
        Some(select) => {
            let chosen = selection(select)?;
            let by = operator.by(cloud);
            let planned =
                acloud_apps::plan_switch(&cloud.base, DEFAULT_COMPONENT_SCOPE, &chosen, &by).await;
            Some(review(runtime, &inventory, &approvals, chosen, planned).await?)
        }
        None => None,
    };
    Ok(ComponentEngineView {
        runtime: status(runtime).await?,
        versions: inventory
            .iter()
            .map(|component| version(component, (&registries, &authors), language))
            .collect(),
        sources: sources(&registries, &trusted, &named(managed, &inventory, language)),
        grants: grants
            .into_iter()
            .map(|grant| ComponentGrantView {
                plugin: grant.plugin,
                supported: is_known_capability(&grant.capability),
                capability: grant.capability,
                resource: Some(grant.resource).filter(|resource| !resource.is_empty()),
            })
            .collect(),
        approvals: approvals.into_iter().map(approval).collect(),
        history,
        review,
    })
}

async fn status(runtime: &Engine) -> Result<Option<ComponentRuntimeView>> {
    match runtime.status().await {
        Ok(status) => Ok(Some(views::status(status))),
        Err(RuntimeFailure::Stopped) => Ok(None),
        Err(error) => Err(views::runtime_failure(error)),
    }
}

async fn history(cloud: &Cloud) -> Result<Vec<ComponentHistoryView>> {
    let mut c = cloud.connection().await?;
    let kept = acloud_apps::kept(&mut c, DEFAULT_COMPONENT_SCOPE).await?;
    let mut history = Vec::with_capacity(kept.len());
    for one in kept {
        let number = Which::Number(one.generation);
        let found = acloud_apps::generation(&mut c, DEFAULT_COMPONENT_SCOPE, number).await?;
        let Some(found) = found else { continue };
        let view = views::generation(found);
        history.push(ComponentHistoryView {
            generation: view.generation,
            rollback_of: view.rollback_of,
            created_at: one.created_at,
            order: view.order,
            edges: view.edges,
        });
    }
    Ok(history)
}

async fn pending_migrations(
    runtime: &Engine,
    order: &[ArtifactRef],
) -> Result<Vec<PendingMigration>> {
    match runtime.pending(order).await {
        Ok(pending) => Ok(pending),
        Err(RuntimeFailure::Stopped) => Ok(Vec::new()),
        Err(error) => Err(views::runtime_failure(error)),
    }
}

fn selection(select: &str) -> Result<Vec<ArtifactRef>> {
    let chosen: Option<Vec<ArtifactRef>> = select
        .split(',')
        .map(|item| {
            item.split_once(':')
                .map(|(plugin, digest)| ArtifactRef::new(plugin, digest))
        })
        .collect();
    chosen
        .filter(|chosen| chosen.len() <= MAX_COMPONENT_NODES)
        .ok_or_else(|| Failure::invalid("select", "expected plugin:digest pairs"))
}

async fn review(
    runtime: &Engine,
    inventory: &[InstalledComponent],
    approvals: &[ComponentEdge],
    selected: Vec<ArtifactRef>,
    planned: std::result::Result<ComponentPlan, ComponentError>,
) -> Result<ComponentReviewView> {
    let chosen: Vec<&InstalledComponent> = inventory
        .iter()
        .filter(|component| selected.iter().any(|wanted| is_artifact(component, wanted)))
        .collect();
    let (plan, problem) = match planned {
        Ok(plan) => {
            let pending = pending_migrations(runtime, &plan.graph.order).await?;
            (Some(views::plan(plan, pending)), None)
        }
        Err(ComponentError::Core(error)) => return Err(error.into()),
        Err(refused) => (None, Some(refused.to_string())),
    };
    Ok(ComponentReviewView {
        bindings: bindings(&chosen, approvals),
        selection: selected
            .into_iter()
            .map(|artifact| ComponentArtifactView {
                plugin: artifact.plugin,
                digest: artifact.digest,
            })
            .collect(),
        plan,
        problem,
    })
}

fn is_artifact(component: &InstalledComponent, wanted: &ArtifactRef) -> bool {
    component.plugin == wanted.plugin && component.digest == wanted.digest
}

fn bindings(
    chosen: &[&InstalledComponent],
    approvals: &[ComponentEdge],
) -> Vec<ComponentBindingView> {
    chosen
        .iter()
        .flat_map(|consumer| {
            consumer.imports.iter().map(move |import| {
                let providers = chosen
                    .iter()
                    .filter(|provider| provider.plugin != consumer.plugin)
                    .filter(|provider| {
                        provider
                            .exports
                            .iter()
                            .any(|export| component_interface_offers(&import.interface, export))
                    })
                    .map(|provider| provider_view(consumer, &import.interface, provider, approvals))
                    .collect();
                ComponentBindingView {
                    consumer: consumer.plugin.clone(),
                    consumer_digest: consumer.digest.clone(),
                    interface: import.interface.clone(),
                    required: import.required,
                    providers,
                }
            })
        })
        .collect()
}

fn provider_view(
    consumer: &InstalledComponent,
    interface: &str,
    provider: &InstalledComponent,
    approvals: &[ComponentEdge],
) -> ComponentProviderView {
    let approved = approvals.iter().any(|edge| {
        edge.consumer == consumer.plugin
            && edge.consumer_digest == consumer.digest
            && edge.interface == interface
            && edge.provider == provider.plugin
            && edge.provider_digest == provider.digest
    });
    ComponentProviderView {
        plugin: provider.plugin.clone(),
        digest: provider.digest.clone(),
        version: provider.version.clone(),
        approved,
    }
}

fn named(
    managed: BTreeMap<String, Vec<String>>,
    inventory: &[InstalledComponent],
    language: &str,
) -> BTreeMap<String, Vec<String>> {
    let name_of = |app: String| {
        let versions = inventory.iter().filter(|one| one.plugin == app);
        let name = versions
            .filter_map(|one| shown_name_in(&one.manifest, language))
            .next_back();
        name.map_or_else(|| app.clone(), str::to_owned)
    };
    let named = managed
        .into_iter()
        .map(|(source, apps)| (source, apps.into_iter().map(name_of).collect()));
    named.collect()
}

fn version(
    component: &InstalledComponent,
    (registries, authors): (&[PluginRegistry], &BTreeMap<String, String>),
    language: &str,
) -> ComponentVersionView {
    let manifest = &component.manifest;
    let name = shown_name_in(manifest, language).unwrap_or(&component.plugin);
    ComponentVersionView {
        plugin: component.plugin.clone(),
        name: name.to_owned(),
        version: component.version.clone(),
        digest: component.digest.clone(),
        authority: component.authority.clone(),
        author_key: authors.get(&component.plugin).cloned(),
        source: component.registry_id.as_ref().map(|id| {
            registries
                .iter()
                .find(|registry| registry.id == *id)
                .map_or_else(|| id.clone(), |registry| registry.name.clone())
        }),
        trusted: component.is_authority_trusted,
        enabled: component.is_enabled,
        imports: component
            .imports
            .iter()
            .map(|import| ComponentImportView {
                interface: import.interface.clone(),
                required: import.required,
            })
            .collect(),
        exports: component.exports.clone(),
        requests: requests(manifest),
    }
}

fn requests(manifest: &Value) -> Vec<ComponentRequestView> {
    let listed = |key: &str| {
        manifest
            .pointer(key)
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
    };
    listed("/capabilities/scopes")
        .filter(|capability| !FREE_INTERFACES.contains(capability))
        .map(|capability| ComponentRequestView {
            supported: is_known_capability(capability),
            capability: capability.to_owned(),
            resource: None,
        })
        .chain(
            listed("/capabilities/http").map(|host| ComponentRequestView {
                supported: is_known_capability("http"),
                capability: "http".to_owned(),
                resource: Some(host.to_owned()),
            }),
        )
        .chain(
            ports(manifest).map(|(port, capability)| ComponentRequestView {
                supported: is_known_capability(capability),
                capability: capability.to_owned(),
                resource: Some(port.to_string()),
            }),
        )
        .chain(outgoing(manifest))
        .chain(signing(manifest))
        .chain(served(manifest))
        .collect()
}

fn ports(manifest: &Value) -> impl Iterator<Item = (u64, &'static str)> {
    let listed = manifest.get("ports").and_then(Value::as_array);
    listed.into_iter().flatten().filter_map(|one| {
        let port = one.get("port").and_then(Value::as_u64)?;
        let is_encrypted = one.get("encryption").is_some_and(|kind| kind == "always");
        Some((port, port_capability(is_encrypted)))
    })
}

fn outgoing(manifest: &Value) -> impl Iterator<Item = ComponentRequestView> {
    let connects = manifest.get("connects").cloned();
    let connects = connects.and_then(|found| serde_json::from_value(found).ok());
    let lookups = manifest.get("lookups").cloned();
    let lookups: Option<LookupsSection> =
        lookups.and_then(|found| serde_json::from_value(found).ok());
    outgoing_permissions(&connects.unwrap_or_default(), lookups.as_ref())
        .into_iter()
        .map(|asked| ComponentRequestView {
            supported: is_known_capability(&asked.capability),
            capability: asked.capability,
            resource: asked.resource,
        })
}

fn signing(manifest: &Value) -> impl Iterator<Item = ComponentRequestView> {
    let keys = manifest.get("signing").and_then(Value::as_object);
    keys.into_iter().flatten().map(|(name, key)| {
        let capability = signing_capability(key.get("kind").is_some());
        ComponentRequestView {
            supported: is_known_capability(capability),
            capability: capability.to_owned(),
            resource: Some(name.clone()),
        }
    })
}

fn served(manifest: &Value) -> impl Iterator<Item = ComponentRequestView> {
    manifest
        .get("serves")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|serve| serve.get("path").and_then(Value::as_str))
        .map(|path| ComponentRequestView {
            supported: is_known_capability("serve"),
            capability: "serve".to_owned(),
            resource: Some(path.to_owned()),
        })
}

fn sources(
    registries: &[PluginRegistry],
    trusted: &[String],
    managed: &BTreeMap<String, Vec<String>>,
) -> Vec<ComponentSourceView> {
    registries
        .iter()
        .filter(|registry| registry.enabled)
        .filter_map(|registry| {
            let key = registry.public_key_ed25519.trim().to_ascii_lowercase();
            (key.len() == KEY_HEX_LENGTH).then(|| ComponentSourceView {
                registry: registry.id.clone(),
                name: registry.name.clone(),
                trusted: trusted.contains(&key),
                managed_apps: managed.get(&registry.id).cloned().unwrap_or_default(),
                key,
            })
        })
        .collect()
}

fn approval(edge: ComponentEdge) -> ComponentApprovalView {
    ComponentApprovalView {
        consumer: edge.consumer,
        consumer_digest: edge.consumer_digest,
        interface: edge.interface,
        provider: edge.provider,
        provider_digest: edge.provider_digest,
    }
}
