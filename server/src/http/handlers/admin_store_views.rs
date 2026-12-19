use std::collections::BTreeMap;

use acloud_api::{
    NetworkZoneView, PluginCatalogItemView, PluginDetailView, PluginGrantView, PluginRegistryView,
    PluginRuntime, PluginStatus, PluginStoreView, ZoneSummary,
};
use acloud_core::Cloud;
use acloud_core::access::{TargetKind, TrustContext, ZoneSnapshot};
use acloud_core::plugins::{InstalledPlugin, PluginRegistry};
use acloud_plugins::{PluginManifest, RegistryPackageEntry};

use crate::http::Result;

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
);

const SUITE_PLUGINS: [SuitePluginEntry; 2] = include!("suite_plugins.in");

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

pub fn builtin_views(
    disabled_apps: &[String],
    snapshot: &ZoneSnapshot,
) -> Vec<PluginCatalogItemView> {
    let mut views: Vec<PluginCatalogItemView> = SUITE_PLUGINS
        .iter()
        .map(
            |(id, name, category, desc, version, icon, shots, video, readme, home)| {
                suite_item_view(
                    disabled_apps,
                    snapshot,
                    SuiteItemSpec {
                        id,
                        name,
                        category,
                        desc,
                        version,
                        author: "a-cloud-dev/plugins",
                        icon_url: Some((*icon).to_owned()),
                        screenshots: shots.iter().map(|shot| (*shot).to_owned()).collect(),
                        video_url: video.map(str::to_owned),
                        readme_url: readme.map(str::to_owned),
                        home_url: home.map(str::to_owned),
                    },
                )
            },
        )
        .collect();
    views.extend(BUILTINS.iter().map(|(id, name, category, desc)| {
        suite_item_view(
            disabled_apps,
            snapshot,
            SuiteItemSpec {
                id,
                name,
                category,
                desc,
                version: env!("CARGO_PKG_VERSION"),
                author: "a.cloud",
                icon_url: None,
                screenshots: Vec::new(),
                video_url: None,
                readme_url: None,
                home_url: Some(format!("/{id}")),
            },
        )
    }));
    views
}

struct SuiteItemSpec<'a> {
    id: &'a str,
    name: &'a str,
    category: &'a str,
    desc: &'a str,
    version: &'a str,
    author: &'a str,
    icon_url: Option<String>,
    screenshots: Vec<String>,
    video_url: Option<String>,
    readme_url: Option<String>,
    home_url: Option<String>,
}

fn suite_item_view(
    disabled_apps: &[String],
    snapshot: &ZoneSnapshot,
    spec: SuiteItemSpec<'_>,
) -> PluginCatalogItemView {
    let enabled = !disabled_apps.iter().any(|off| off == spec.id);
    let min_zone = snapshot
        .policies
        .get(&(TargetKind::App, spec.id.to_owned()))
        .map_or_else(|| "public".to_owned(), |p| p.min_zone_id.clone());
    PluginCatalogItemView {
        id: spec.id.to_owned(),
        name: spec.name.to_owned(),
        version: spec.version.to_owned(),
        description: spec.desc.to_owned(),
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
        installed: true,
        enabled,
        installed_version: Some(spec.version.to_owned()),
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

pub fn registry_view(row: &PluginRegistry) -> PluginRegistryView {
    let plugin_count = row
        .cached_index_json
        .as_array()
        .and_then(|arr| u32::try_from(arr.len()).ok())
        .unwrap_or(0);
    PluginRegistryView {
        id: row.id.clone(),
        name: row.name.clone(),
        url: row.url.clone(),
        public_key_ed25519: row.public_key_ed25519.clone(),
        enabled: row.enabled,
        synced_at: row.synced_at,
        plugin_count,
    }
}

pub async fn build_store_view(
    cloud: &Cloud,
    snapshot: &ZoneSnapshot,
    trust: &TrustContext,
) -> Result<PluginStoreView> {
    let (records, registries, settings) = tokio::try_join!(
        cloud.plugins.list_plugins(),
        cloud.plugins.list_registries(),
        cloud.instance.read(),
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
    let catalog = catalog_from_registries(&registries, &installed_map);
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

fn catalog_from_registries(
    registries: &[PluginRegistry],
    installed_map: &BTreeMap<String, PluginCatalogItemView>,
) -> Vec<PluginCatalogItemView> {
    let mut catalog = Vec::new();
    for reg in registries {
        let Ok(entries) =
            serde_json::from_value::<Vec<RegistryPackageEntry>>(reg.cached_index_json.clone())
        else {
            continue;
        };
        for entry in entries {
            let existing = installed_map.get(&entry.id);
            catalog.push(PluginCatalogItemView {
                id: entry.id,
                name: entry.name,
                version: entry.version.clone(),
                description: entry.description,
                category: entry.category,
                runtime: match entry.runtime.as_str() {
                    "http" => PluginRuntime::Http,
                    _ => PluginRuntime::Wasm,
                },
                icon_url: None,
                screenshots: Vec::new(),
                video_url: None,
                readme_url: None,
                home_url: None,
                author: entry.author,
                registry_id: Some(reg.id.clone()),
                min_zone: entry.min_zone,
                depends_on: entry.depends_on,
                scopes: entry.scopes,
                http_hosts: entry.http_hosts,
                installed: existing.is_some(),
                enabled: existing.is_some_and(|e| e.enabled),
                installed_version: existing.map(|e| e.version.clone()),
                builtin: false,
                has_update: existing.is_some_and(|e| e.version != entry.version),
                status: existing.map_or(PluginStatus::Disabled, |e| e.status),
                last_error: existing.and_then(|e| e.last_error.clone()),
                config_fields: Vec::new(),
                slots: Vec::new(),
            });
        }
    }
    catalog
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
