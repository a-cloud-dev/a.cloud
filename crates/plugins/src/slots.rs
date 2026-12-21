use std::time::Instant;

use acloud_api::{
    PluginEditorView, PluginNavItem, PluginSlotView, PluginTestConnectionResponse, ResourceAccess,
};
use acloud_core::access::{AccessDecision, TargetKind, TrustContext, ZoneSnapshot, decide};
use acloud_core::plugins::InstalledPlugin;

use crate::error::{PluginError, Result};
use crate::manager::PluginManager;
use crate::manifest::PluginManifest;
use crate::wasm::DEFAULT_FUEL;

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

    pub fn active_editors(
        &self,
        snapshot: &ZoneSnapshot,
        trust: &TrustContext,
    ) -> Vec<PluginEditorView> {
        let Ok(guard) = self.loaded.read() else {
            return Vec::new();
        };
        let mut editors = Vec::new();
        for loaded in guard.values() {
            if !loaded.record.enabled || loaded.manifest.contributes.editors.is_empty() {
                continue;
            }
            let decision = decide(snapshot, trust, TargetKind::Plugin, &loaded.manifest.id);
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
            let has = |scope: &str| loaded.grants.iter().any(|grant| grant == scope);
            if !has("files:read") {
                continue;
            }
            for mut editor in loaded.manifest.editor_views(&access) {
                if !has("files:write") {
                    if matches!(editor.mode, acloud_api::PluginSlotMode::Engine) {
                        continue;
                    }
                    editor.capabilities.retain(|cap| cap != "edit");
                    editor.templates.clear();
                }
                editors.push(editor);
            }
        }
        editors.sort_by(|a, b| a.title.cmp(&b.title));
        editors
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

    pub async fn read_asset(&self, plugin_id: &str, version: &str, path: &str) -> Result<Vec<u8>> {
        let clean = crate::package::sanitize_entry_path(path)?;
        let loaded = self.load_or_get(plugin_id).await?;
        if loaded.record.version != version {
            return Err(PluginError::NotFound(format!("{plugin_id}@{version}")));
        }
        loaded
            .files
            .get(&clean)
            .cloned()
            .ok_or_else(|| PluginError::NotFound(clean))
    }

    pub async fn test_connection(&self, plugin_id: &str) -> Result<PluginTestConnectionResponse> {
        let started = Instant::now();
        let loaded = self.load_or_get(plugin_id).await?;
        if loaded.manifest.runtime == "http"
            && let Some(endpoint) = loaded.manifest.http_endpoint.as_deref()
        {
            return Ok(self.sidecar.health(endpoint).await);
        }
        if let Some(wasm_bytes) = loaded.wasm.as_deref() {
            let ok = self.wasm.health(
                plugin_id,
                &loaded.record.package_sha256,
                wasm_bytes,
                DEFAULT_FUEL,
            )?;
            return Ok(PluginTestConnectionResponse {
                ok,
                latency_ms: u64::try_from(started.elapsed().as_millis()).unwrap_or(0),
                message: if ok {
                    "WASM runtime healthy".to_owned()
                } else {
                    "WASM health check returned unhealthy".to_owned()
                },
            });
        }
        Ok(PluginTestConnectionResponse {
            ok: true,
            latency_ms: 0,
            message: "Built-in module active".to_owned(),
        })
    }
}
