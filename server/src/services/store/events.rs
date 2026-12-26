use std::collections::BTreeSet;

use acloud_api::{StoreSubscription, StoreSubscriptionView};
use acloud_core::Cloud;
use acloud_core::iam::By;
use acloud_core::plugins::{
    self, ArtifactRef, ComponentArtifact, ComponentError, ComponentStaging, ComponentSubscription,
    DEFAULT_COMPONENT_SCOPE, Which, platform_event_sentence,
};
use acloud_plugins::PluginManifest;
use acloud_plugins::listing::localized;

use super::catalog::manifest_of;
use super::package::Package;

const PLATFORM: &str = "platform";

pub(crate) struct Offered {
    pub(crate) views: Vec<StoreSubscriptionView>,
    pub(crate) blocked: Option<String>,
}

pub(crate) fn available(
    views: &[StoreSubscriptionView],
) -> impl Iterator<Item = &StoreSubscription> {
    views
        .iter()
        .filter(|view| view.is_available)
        .map(|view| &view.subscription)
}

pub(crate) fn approved(views: &[StoreSubscriptionView]) -> Vec<ComponentSubscription> {
    available(views)
        .map(|one| ComponentSubscription {
            consumer: one.consumer.clone(),
            consumer_digest: one.consumer_digest.clone(),
            source: one.source.clone(),
            name: one.name.clone(),
            approved: true,
            text: None,
            sender: None,
            undeclared: false,
        })
        .collect()
}

pub(crate) async fn offered(
    by: &By<'_>,
    cloud: &Cloud,
    package: &Package,
    registry: &str,
    (is_update, language): (bool, &str),
) -> Result<Offered, acloud_base::Error> {
    let nothing = |blocked| Offered {
        views: Vec::new(),
        blocked,
    };
    let found = match preview(cloud, package, registry, by).await {
        Ok(found) => found,
        Err(ComponentError::Core(error)) => return Err(error),
        Err(refused) => return Ok(nothing(Some(refused.to_string()))),
    };
    let plugin = package.manifest.id.as_str();
    let held = held(cloud).await?;
    let sent_before = sent_by(cloud, plugin).await?;
    let shown = found.into_iter().filter(|one| {
        let is_newly_sent = one.sender.as_deref() == Some(plugin)
            && !one.approved
            && !one.undeclared
            && !sent_before.contains(&one.name);
        one.consumer == plugin || is_newly_sent
    });
    let refused =
        plugins::refusals(&mut *cloud.connection().await?, DEFAULT_COMPONENT_SCOPE).await?;
    let mut views = Vec::new();
    for one in shown {
        let is_turned_off = refused.event(&one.consumer, &one.source, &one.name);
        let is_own = one.consumer == plugin;
        let was_heard =
            held.contains(&(one.consumer.clone(), one.source.clone(), one.name.clone()));
        let is_new = !was_heard && (is_update || !is_own);
        let mut view = view(cloud, one, Some(&package.manifest), language).await?;
        view.is_new = is_new && !is_turned_off;
        view.is_turned_off = is_turned_off;
        views.push(view);
    }
    views.sort_by_key(|view| !view.is_new);
    Ok(Offered {
        views,
        blocked: None,
    })
}

pub(crate) async fn installed(
    cloud: &Cloud,
    plugin: &str,
    language: &str,
) -> Result<Vec<StoreSubscriptionView>, acloud_base::Error> {
    let members = members(cloud).await?;
    let found = plugins::subscriptions(
        &mut *cloud.connection().await?,
        DEFAULT_COMPONENT_SCOPE,
        &members,
    )
    .await?;
    let mut views = Vec::new();
    for one in found.into_iter().filter(|one| one.consumer == plugin) {
        let is_turned_off = !one.approved && !one.undeclared;
        let mut found = view(cloud, one, None, language).await?;
        found.is_turned_off = is_turned_off;
        views.push(found);
    }
    Ok(views)
}

async fn sent_by(cloud: &Cloud, plugin: &str) -> Result<BTreeSet<String>, acloud_base::Error> {
    let found = plugins::installed_app(&mut *cloud.connection().await?, plugin).await?;
    let manifest = found.as_ref().and_then(manifest_of);
    Ok(manifest
        .into_iter()
        .flat_map(|found| found.events)
        .map(|event| event.name)
        .collect())
}

async fn members(cloud: &Cloud) -> Result<Vec<ArtifactRef>, acloud_base::Error> {
    let active = plugins::generation(
        &mut *cloud.connection().await?,
        DEFAULT_COMPONENT_SCOPE,
        Which::Active,
    )
    .await?;
    Ok(active.map(|found| found.graph.order).unwrap_or_default())
}

async fn held(cloud: &Cloud) -> Result<BTreeSet<(String, String, String)>, acloud_base::Error> {
    let members = members(cloud).await?;
    let found = plugins::subscriptions(
        &mut *cloud.connection().await?,
        DEFAULT_COMPONENT_SCOPE,
        &members,
    )
    .await?;
    Ok(found
        .into_iter()
        .filter(|one| one.approved)
        .map(|one| (one.consumer, one.source, one.name))
        .collect())
}

async fn preview(
    cloud: &Cloud,
    package: &Package,
    registry: &str,
    by: &By<'_>,
) -> Result<Vec<ComponentSubscription>, ComponentError> {
    let component = &package.component;
    let Ok((imports, exports)) = &component.interfaces else {
        return Ok(Vec::new());
    };
    let manifest =
        serde_json::to_value(&package.manifest).map_err(|_| ComponentError::AdmissionRefused)?;
    let blob_hash = blake3::hash(&component.code).to_hex().to_string();
    let staging = ComponentStaging {
        artifact: ComponentArtifact {
            plugin_id: &package.manifest.id,
            version: &package.manifest.version,
            digest: &component.digest,
            blob_hash: &blob_hash,
            authority: &component.authority,
        },
        manifest: &manifest,
        imports,
        exports,
        migrations: &component.migrations,
        registry_id: Some(registry),
    };
    cloud
        .plugins
        .installer
        .preview_subscriptions(DEFAULT_COMPONENT_SCOPE, &staging, by)
        .await
}

async fn view(
    cloud: &Cloud,
    one: ComponentSubscription,
    offering: Option<&PluginManifest>,
    language: &str,
) -> Result<StoreSubscriptionView, acloud_base::Error> {
    let is_german = language == "de";
    let sender = one.sender.as_deref().unwrap_or(&one.source);
    let sender = name_of(cloud, sender, offering, language).await?;
    let receiver = name_of(cloud, &one.consumer, offering, language).await?;
    let sentence = match one.source.as_str() {
        PLATFORM => platform_event_sentence(&one.name, language).map(str::to_owned),
        _ => one
            .text
            .map(|text| localized(&text, language, "").to_owned()),
    };
    let title = sentence.unwrap_or_else(|| {
        if is_german {
            "Ein Ereignis, das diese App gern erfahren würde".to_owned()
        } else {
            "An event this app would like to hear about".to_owned()
        }
    });
    let hint = if is_german {
        format!("{receiver} erfährt das von: {sender}")
    } else {
        format!("{receiver} learns this from: {sender}")
    };
    Ok(StoreSubscriptionView {
        subscription: StoreSubscription {
            consumer: one.consumer,
            consumer_digest: one.consumer_digest,
            source: one.source,
            name: one.name,
        },
        title,
        hint,
        is_new: false,
        is_available: !one.undeclared,
        is_turned_off: false,
    })
}

pub(crate) async fn name_of(
    cloud: &Cloud,
    plugin: &str,
    offering: Option<&PluginManifest>,
    language: &str,
) -> Result<String, acloud_base::Error> {
    let is_german = language == "de";
    if plugin == PLATFORM {
        let server = if is_german {
            "diesem Server"
        } else {
            "this server"
        };
        return Ok(server.to_owned());
    }
    let known = match offering.filter(|manifest| manifest.id == plugin) {
        Some(manifest) => Some(manifest.clone()),
        None => plugins::installed_app(&mut *cloud.connection().await?, plugin)
            .await?
            .as_ref()
            .and_then(manifest_of),
    };
    Ok(match known {
        Some(manifest) => manifest
            .listing
            .names
            .get(language)
            .cloned()
            .unwrap_or(manifest.name),
        None if is_german => "einer App, die nicht installiert ist".to_owned(),
        None => "an app that is not installed".to_owned(),
    })
}
