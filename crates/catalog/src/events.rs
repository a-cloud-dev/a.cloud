use std::collections::BTreeSet;

use acloud_api::{StoreSubscription, StoreSubscriptionView};
use acloud_apps::{
    ComponentArtifact, ComponentError, ComponentStaging, ComponentSubscription,
    DEFAULT_COMPONENT_SCOPE, platform_event_sentence,
};
use acloud_base::Db;
use acloud_people::By;
use acloud_plugins::PluginManifest;
use acloud_plugins::listing::localized;
use sqlx::PgConnection;

use super::package::Package;
use super::standing::Standing;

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
    db: &Db,
    package: &Package,
    registry: &str,
    (standing, language): (&Standing, &str),
) -> Result<Offered, acloud_base::Error> {
    let nothing = |blocked| Offered {
        views: Vec::new(),
        blocked,
    };
    let found = match preview(db, package, registry, by).await {
        Ok(found) => found,
        Err(ComponentError::Core(error)) => return Err(error),
        Err(refused) => return Ok(nothing(Some(refused.to_string()))),
    };
    let plugin = package.manifest.id.as_str();
    let is_update = standing.app(plugin).is_some();
    let held = held(standing);
    let sent_before = standing.sent_by(plugin);
    let shown = found.into_iter().filter(|one| {
        let is_newly_sent = one.sender.as_deref() == Some(plugin)
            && !one.approved
            && !one.undeclared
            && !sent_before.contains(&one.name);
        one.consumer == plugin || is_newly_sent
    });
    let mut views = Vec::new();
    for one in shown {
        let is_turned_off = standing
            .refused
            .event(&one.consumer, &one.source, &one.name);
        let is_own = one.consumer == plugin;
        let was_heard = held.contains(&(
            one.consumer.as_str(),
            one.source.as_str(),
            one.name.as_str(),
        ));
        let is_new = !was_heard && (is_update || !is_own);
        let mut view = view(standing, one, Some(&package.manifest), language);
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

pub fn subscriptions(
    standing: &Standing,
    plugin: &str,
    language: &str,
) -> Vec<StoreSubscriptionView> {
    let own = standing.subscriptions.iter();
    own.filter(|one| one.consumer == plugin)
        .map(|one| StoreSubscriptionView {
            is_turned_off: !one.approved && !one.undeclared,
            ..view(standing, one.clone(), None, language)
        })
        .collect()
}

fn held(standing: &Standing) -> BTreeSet<(&str, &str, &str)> {
    let heard = standing.subscriptions.iter().filter(|one| one.approved);
    heard
        .map(|one| {
            (
                one.consumer.as_str(),
                one.source.as_str(),
                one.name.as_str(),
            )
        })
        .collect()
}

async fn preview(
    db: &Db,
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
        files: &[],
        registry_id: Some(registry),
        author: component.author.as_ref(),
    };
    acloud_apps::preview(db, DEFAULT_COMPONENT_SCOPE, &staging, by).await
}

fn view(
    standing: &Standing,
    one: ComponentSubscription,
    offering: Option<&PluginManifest>,
    language: &str,
) -> StoreSubscriptionView {
    let is_german = language == "de";
    let sender = one.sender.as_deref().unwrap_or(&one.source);
    let sender = standing.name_of(sender, offering, language);
    let receiver = standing.name_of(&one.consumer, offering, language);
    let title = event_title(&one, language);
    let hint = if is_german {
        format!("{receiver} erfährt das von: {sender}")
    } else {
        format!("{receiver} learns this from: {sender}")
    };
    StoreSubscriptionView {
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
    }
}

pub(crate) fn event_title(one: &ComponentSubscription, language: &str) -> String {
    let sentence = match one.source.as_str() {
        PLATFORM => platform_event_sentence(&one.name, language),
        _ => one.text.as_ref().map(|text| localized(text, language, "")),
    };
    let unknown = if language == "de" {
        "Ein Ereignis, das diese App gern erfahren würde"
    } else {
        "An event this app would like to hear about"
    };
    sentence.unwrap_or(unknown).to_owned()
}

pub async fn name_of(
    c: &mut PgConnection,
    plugin: &str,
    language: &str,
) -> Result<String, acloud_base::Error> {
    let known = acloud_apps::shown_name(c, plugin, language).await?;
    Ok(named(plugin, known.as_deref(), language))
}

pub(crate) fn named(plugin: &str, known: Option<&str>, language: &str) -> String {
    let (server, gone) = if language == "de" {
        ("diesem Server", "einer App, die nicht installiert ist")
    } else {
        ("this server", "an app that is not installed")
    };
    if plugin == PLATFORM {
        return server.to_owned();
    }
    known.unwrap_or(gone).to_owned()
}
