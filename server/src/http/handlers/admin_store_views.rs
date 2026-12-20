use std::collections::BTreeMap;

use acloud_api::{
    NetworkZoneView, PluginCatalogItemView, PluginDetailView, PluginGrantView, PluginReleaseView,
    PluginRuntime, PluginStatus, PluginStoreView, ZoneSummary,
};
use acloud_core::Cloud;
use acloud_core::access::{TargetKind, TrustContext, ZoneSnapshot};
use acloud_core::plugins::InstalledPlugin;
use acloud_plugins::PluginManifest;

use crate::http::Result;
use crate::http::handlers::admin_store_registry::{catalog_from_registries, registry_view};

type NativeRelease = (
    &'static str,
    Option<&'static str>,
    &'static [(&'static str, &'static [&'static str])],
);

type SuitePluginEntry = (
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    &'static [&'static str],
    Option<&'static str>,
    Option<&'static str>,
    Option<&'static str>,
    &'static [(&'static str, &'static str)],
    &'static [NativeRelease],
);

const SUITE_PLUGINS: [SuitePluginEntry; 2] = include!("suite_plugins.in");

pub(crate) fn suite_home(id: &str) -> Option<&'static str> {
    SUITE_PLUGINS
        .iter()
        .find(|entry| entry.0 == id)
        .and_then(|entry| entry.9)
}

const BUILTINS: [(&str, &str, &str, &str); 6] = [
    (
        "files",
        "Files",
        "storage",
        "Cloud drive, sharing, versions and WebDAV",
    ),
    (
        "calendar",
        "Calendar",
        "productivity",
        "Calendars, events, invitations and CalDAV",
    ),
    (
        "chat",
        "Chat",
        "communication",
        "Matrix messaging, threads, media and calls",
    ),
    (
        "contacts",
        "Contacts",
        "productivity",
        "Address books, vCards and CardDAV",
    ),
    (
        "mail",
        "Mail",
        "communication",
        "Webmail, SMTP/IMAP and domains",
    ),
    (
        "meet",
        "Meet",
        "communication",
        "Video conferences and guest rooms",
    ),
];

pub fn parse_status(raw: &str) -> PluginStatus {
    match raw {
        "disabled" => PluginStatus::Disabled,
        "error" => PluginStatus::Error,
        _ => PluginStatus::Active,
    }
}

pub fn installed_view(record: &InstalledPlugin, present_keys: &[String]) -> PluginCatalogItemView {
    if let Ok(manifest) = serde_json::from_value::<PluginManifest>(record.manifest_json.clone()) {
        return manifest.to_catalog_view(
            true,
            record.enabled,
            parse_status(&record.status),
            record.last_error.clone(),
            record.source_registry_id.clone(),
            present_keys,
        );
    }
    PluginCatalogItemView {
        id: record.id.clone(),
        name: record.id.clone(),
        version: record.version.clone(),
        description: String::new(),
        descriptions: None,
        changelog: None,
        category: "other".to_owned(),
        runtime: PluginRuntime::Wasm,
        icon_url: None,
        screenshots: Vec::new(),
        video_url: None,
        readme_url: None,
        home_url: None,
        author: String::new(),
        registry_id: record.source_registry_id.clone(),
        min_zone: "vpn".to_owned(),
        depends_on: Vec::new(),
        scopes: Vec::new(),
        http_hosts: Vec::new(),
        installed: true,
        enabled: record.enabled,
        installed_version: Some(record.version.clone()),
        builtin: record.runtime == "builtin",
        has_update: false,
        status: parse_status(&record.status),
        last_error: record.last_error.clone(),
        config_fields: Vec::new(),
        slots: Vec::new(),
    }
}

pub fn native_suite_view(
    id: &str,
    enabled: Option<bool>,
    snapshot: &ZoneSnapshot,
) -> Option<PluginCatalogItemView> {
    let (
        id,
        name,
        category,
        desc,
        version,
        icon,
        shots,
        video,
        readme,
        home,
        descriptions,
        changelog,
    ) = SUITE_PLUGINS.iter().find(|entry| entry.0 == id)?;
    Some(suite_item_view(
        enabled,
        snapshot,
        SuiteItemSpec {
            id,
            name,
            category,
            desc,
            descriptions,
            changelog,
            version,
            author: "a-cloud-dev/plugins",
            icon_url: Some((*icon).to_owned()),
            screenshots: shots.iter().map(|shot| (*shot).to_owned()).collect(),
            video_url: video.map(str::to_owned),
            readme_url: readme.map(str::to_owned),
            home_url: home.map(str::to_owned),
        },
    ))
}

fn builtin_views(disabled_apps: &[String], snapshot: &ZoneSnapshot) -> Vec<PluginCatalogItemView> {
    BUILTINS
        .iter()
        .map(|(id, name, category, desc)| {
            suite_item_view(
                Some(!disabled_apps.iter().any(|off| off == id)),
                snapshot,
                SuiteItemSpec {
                    id,
                    name,
                    category,
                    desc,
                    descriptions: &[],
                    changelog: &[],
                    version: env!("CARGO_PKG_VERSION"),
                    author: "a.cloud",
                    icon_url: None,
                    screenshots: Vec::new(),
                    video_url: None,
                    readme_url: None,
                    home_url: Some(format!("/{id}")),
                },
            )
        })
        .collect()
}

struct SuiteItemSpec<'a> {
    id: &'a str,
    name: &'a str,
    category: &'a str,
    desc: &'a str,
    descriptions: &'a [(&'static str, &'static str)],
    changelog: &'a [NativeRelease],
    version: &'a str,
    author: &'a str,
    icon_url: Option<String>,
    screenshots: Vec<String>,
    video_url: Option<String>,
    readme_url: Option<String>,
    home_url: Option<String>,
}

fn suite_item_view(
    state: Option<bool>,
    snapshot: &ZoneSnapshot,
    spec: SuiteItemSpec<'_>,
) -> PluginCatalogItemView {
    let enabled = state.unwrap_or(false);
    let min_zone = snapshot
        .policies
        .get(&(TargetKind::App, spec.id.to_owned()))
        .map_or_else(|| "public".to_owned(), |p| p.min_zone_id.clone());
    PluginCatalogItemView {
        id: spec.id.to_owned(),
        name: spec.name.to_owned(),
        version: spec.version.to_owned(),
        description: spec.desc.to_owned(),
        descriptions: (!spec.descriptions.is_empty()).then(|| {
            spec.descriptions
                .iter()
                .map(|(locale, description)| ((*locale).to_owned(), (*description).to_owned()))
                .collect()
        }),
        changelog: (!spec.changelog.is_empty()).then(|| {
            spec.changelog
                .iter()
                .map(|(version, date, translated)| PluginReleaseView {
                    version: (*version).to_owned(),
                    date: date.map(str::to_owned),
                    entries: translated
                        .iter()
                        .map(|(locale, entries)| {
                            (
                                (*locale).to_owned(),
                                entries.iter().map(|entry| (*entry).to_owned()).collect(),
                            )
                        })
                        .collect(),
                })
                .collect()
        }),
        category: spec.category.to_owned(),
        runtime: PluginRuntime::Builtin,
        icon_url: spec.icon_url,
        screenshots: spec.screenshots,
        video_url: spec.video_url,
        readme_url: spec.readme_url,
        home_url: spec.home_url,
        author: spec.author.to_owned(),
        registry_id: None,
        min_zone,
        depends_on: Vec::new(),
        scopes: Vec::new(),
        http_hosts: Vec::new(),
        installed: state.is_some(),
        enabled,
        installed_version: state.map(|_| spec.version.to_owned()),
        builtin: true,
        has_update: false,
        status: if enabled {
            PluginStatus::Active
        } else {
            PluginStatus::Disabled
        },
        last_error: None,
        config_fields: Vec::new(),
        slots: Vec::new(),
    }
}

pub async fn build_store_view(
    cloud: &Cloud,
    snapshot: &ZoneSnapshot,
    trust: &TrustContext,
) -> Result<PluginStoreView> {
    let (records, registries, settings, suite_apps) = tokio::try_join!(
        cloud.plugins.list_plugins(),
        cloud.plugins.list_registries(),
        cloud.instance.read(),
        cloud.instance.suite_app_states(),
    )?;
    let mut installed = builtin_views(&settings.disabled_apps, snapshot);
    let mut installed_map = BTreeMap::new();
    for record in &records {
        let cfgs = cloud
            .plugins
            .list_configs(&record.id, "instance", "")
            .await?;
        let keys: Vec<String> = cfgs.into_iter().map(|c| c.key).collect();
        let view = installed_view(record, &keys);
        installed_map.insert(record.id.clone(), view.clone());
        installed.push(view);
    }
    let mut catalog = Vec::new();
    for (id, ..) in &SUITE_PLUGINS {
        if let Some(view) = native_suite_view(id, suite_apps.get(*id).copied(), snapshot) {
            if view.installed {
                installed.push(view);
            } else {
                catalog.push(view);
            }
        }
    }
    catalog.extend(
        catalog_from_registries(&registries, &installed_map)
            .into_iter()
            .filter(|item| {
                suite_home(&item.id).is_none() || suite_apps.get(&item.id) == Some(&true)
            }),
    );
    installed.retain(|item| {
        item.builtin || suite_home(&item.id).is_none() || suite_apps.contains_key(&item.id)
    });
    let zones = zone_views(snapshot);
    Ok(PluginStoreView {
        installed,
        catalog,
        registries: registries.iter().map(registry_view).collect(),
        current_zone: ZoneSummary {
            id: trust.zone_id.clone(),
            label: trust.zone_label.clone(),
            rank: trust.rank,
        },
        zones,
    })
}

fn zone_views(snapshot: &ZoneSnapshot) -> Vec<NetworkZoneView> {
    snapshot
        .zones
        .iter()
        .map(|z| NetworkZoneView {
            id: z.id.clone(),
            label: z.label.clone(),
            rank: z.rank,
            cidrs: z.cidrs.clone(),
            proxy_header_value: z.proxy_header_value.clone(),
        })
        .collect()
}

pub async fn build_detail_view(
    cloud: &Cloud,
    snapshot: &ZoneSnapshot,
    record: &InstalledPlugin,
) -> Result<PluginDetailView> {
    let (grants, configs) = tokio::try_join!(
        cloud.plugins.list_grants(&record.id),
        cloud.plugins.list_configs(&record.id, "instance", ""),
    )?;
    let present_keys: Vec<String> = configs.iter().map(|c| c.key.clone()).collect();
    let mut config_values = BTreeMap::new();
    for entry in configs {
        if !entry.is_secret {
            config_values.insert(entry.key, entry.value_ciphertext);
        }
    }
    let policy = snapshot
        .policies
        .get(&(TargetKind::Plugin, record.id.clone()));
    let zones = snapshot
        .zones
        .iter()
        .map(|z| NetworkZoneView {
            id: z.id.clone(),
            label: z.label.clone(),
            rank: z.rank,
            cidrs: z.cidrs.clone(),
            proxy_header_value: z.proxy_header_value.clone(),
        })
        .collect();
    Ok(PluginDetailView {
        plugin: installed_view(record, &present_keys),
        grants: grants
            .into_iter()
            .map(|g| PluginGrantView {
                scope: g.scope,
                resource: g.resource,
                granted_at: g.granted_at,
            })
            .collect(),
        config_values,
        zones,
        min_zone_id: policy.map_or_else(|| "vpn".to_owned(), |p| p.min_zone_id.clone()),
        outside_ui: policy.map_or_else(|| "lock".to_owned(), |p| p.outside_ui.as_str().to_owned()),
        mask_metadata: policy.is_some_and(|p| p.mask_metadata),
    })
}
