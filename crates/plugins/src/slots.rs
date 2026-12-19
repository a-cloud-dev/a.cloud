use acloud_api::{PluginNavItem, PluginSlotView, ResourceAccess};
use acloud_core::access::{AccessDecision, TargetKind, TrustContext, ZoneSnapshot, decide};
use acloud_core::plugins::InstalledPlugin;

use crate::error::Result;
use crate::manager::PluginManager;
use crate::manifest::PluginManifest;

impl PluginManager {
    pub async fn active_manifests(&self) -> Result<Vec<(InstalledPlugin, PluginManifest)>> {
        let records = self.cloud_ref().plugins.list_plugins().await?;
        let mut out = Vec::new();
        for record in records {
            if !record.enabled {
                continue;
            }
            if let Ok(manifest) =
                serde_json::from_value::<PluginManifest>(record.manifest_json.clone())
            {
                out.push((record, manifest));
            }
        }
        Ok(out)
    }

    pub fn active_nav_items(&self) -> Vec<PluginNavItem> {
        let Ok(guard) = self.loaded.read() else {
            return Vec::new();
        };
        let mut items: Vec<PluginNavItem> = guard
            .values()
            .filter(|loaded| {
                loaded.record.enabled
                    && loaded
                        .manifest
                        .contributes
                        .slots
                        .iter()
                        .any(|slot| slot.target == "app.main")
            })
            .map(|loaded| PluginNavItem {
                id: loaded.manifest.id.clone(),
                name: loaded.manifest.name.clone(),
                href: format!("/apps/{}", loaded.manifest.id),
                icon_url: loaded.manifest.icon.as_deref().map(|path| {
                    format!(
                        "/plugin-assets/{}/{}/{}",
                        loaded.manifest.id,
                        loaded.manifest.version,
                        path.trim_start_matches('/')
                    )
                }),
            })
            .collect();
        items.sort_by(|a, b| a.name.cmp(&b.name));
        items
    }

    pub async fn slots_for_target(
        &self,
        target: &str,
        snapshot: &ZoneSnapshot,
        trust: &TrustContext,
    ) -> Result<Vec<PluginSlotView>> {
        let manifests = self.active_manifests().await?;
        let mut out = Vec::new();
        for (_, manifest) in manifests {
            let decision = decide(snapshot, trust, TargetKind::Plugin, &manifest.id);
            let access = match decision {
                AccessDecision::Allowed => ResourceAccess::Available,
                AccessDecision::Hidden { .. } => continue,
                AccessDecision::Locked {
                    required_zone,
                    zone_label,
                    ..
                } => ResourceAccess::ZoneRestricted {
                    required_zone,
                    zone_label,
                },
            };
            for slot in manifest.slot_views(&access) {
                if target.is_empty() || slot.target == target {
                    out.push(slot);
                }
            }
        }
        Ok(out)
    }
}
