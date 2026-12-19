use std::collections::{BTreeMap, HashMap};
use std::path::Path;
use std::sync::{Arc, RwLock};
use std::time::Instant;

use acloud_api::{PluginActionResponse, PluginTestConnectionResponse};
use acloud_core::access::{ExposurePolicy, OutsideUi, TargetKind, TrustContext, ZoneSnapshot};
use acloud_core::plugins::{InstalledPlugin, NewInstalledPlugin};
use acloud_core::{CHANNEL_PLUGINS_CHANGED, Cloud};
use bytes::Bytes;
use futures_util::stream;
use serde_json::Value;
use tokio::io::AsyncReadExt;

use crate::capability::CapabilityGuard;
use crate::error::{PluginError, Result};
use crate::host_api::HostBridge;
use crate::http_sidecar::HttpSidecar;
use crate::manifest::PluginManifest;
use crate::package::{ExtractedPackage, verify_and_extract};
use crate::registry::RegistryClient;
use crate::wasm::{DEFAULT_FUEL, WasmCall, WasmHost};

#[derive(Clone, Debug, Default)]
pub struct InstallOptions {
    pub expected_sha256: Option<String>,
    pub signature: Option<(String, String)>,
    pub source_registry_id: Option<String>,
    pub installed_by: Option<i64>,
    pub granted_scopes: Option<Vec<String>>,
    pub min_zone_override: Option<String>,
}

#[derive(Clone)]
pub struct LoadedPlugin {
    pub record: InstalledPlugin,
    pub manifest: PluginManifest,
    pub wasm: Option<Vec<u8>>,
    pub files: BTreeMap<String, Vec<u8>>,
}

#[derive(Clone)]
pub struct PluginManager {
    cloud: Cloud,
    wasm: WasmHost,
    sidecar: HttpSidecar,
    registry: RegistryClient,
    pub(crate) loaded: Arc<RwLock<HashMap<String, Arc<LoadedPlugin>>>>,
}

impl PluginManager {
    pub fn new(
        cloud: Cloud,
        wasm_cache_dir: Option<&Path>,
        zone_workers: BTreeMap<String, String>,
    ) -> Result<Self> {
        Ok(Self {
            cloud,
            wasm: WasmHost::new(wasm_cache_dir)?,
            sidecar: HttpSidecar::new(zone_workers)?,
            registry: RegistryClient::new()?,
            loaded: Arc::new(RwLock::new(HashMap::new())),
        })
    }

    pub(crate) fn cloud_ref(&self) -> &Cloud {
        &self.cloud
    }

    pub fn registry(&self) -> &RegistryClient {
        &self.registry
    }

    pub async fn install_acpkg(
        &self,
        bytes: &[u8],
        options: InstallOptions,
    ) -> Result<InstalledPlugin> {
        let sig_ref = options
            .signature
            .as_ref()
            .map(|(pub_key, sig)| (pub_key.as_str(), sig.as_str()));
        let extracted = verify_and_extract(bytes, options.expected_sha256.as_deref(), sig_ref)?;
        if let Some(wasm_bytes) = &extracted.wasm {
            self.wasm
                .warm(&extracted.manifest.id, &extracted.sha256, wasm_bytes)?;
        }
        let stored = self
            .cloud
            .blobs
            .store(
                stream::iter([Ok::<Bytes, std::io::Error>(Bytes::copy_from_slice(bytes))]),
                Some(16 * 1024 * 1024),
            )
            .await?;
        let manifest_json = serde_json::to_value(&extracted.manifest)
            .map_err(|error| PluginError::InvalidManifest(error.to_string()))?;
        let record = self
            .cloud
            .plugins
            .upsert_plugin(&NewInstalledPlugin {
                id: extracted.manifest.id.clone(),
                version: extracted.manifest.version.clone(),
                source_registry_id: options.source_registry_id,
                runtime: extracted.manifest.runtime.clone(),
                manifest_json,
                package_blob_hash: stored.hash,
                package_sha256: extracted.sha256.clone(),
                enabled: true,
                installed_by: options.installed_by,
            })
            .await?;
        let scopes = options
            .granted_scopes
            .unwrap_or_else(|| extracted.manifest.capabilities.scopes.clone());
        self.cloud
            .plugins
            .replace_grants(&record.id, &scopes, options.installed_by)
            .await?;
        self.ensure_default_zone_policy(&extracted.manifest, options.min_zone_override)
            .await?;
        self.put_loaded(record.clone(), extracted);
        Ok(record)
    }

    async fn ensure_default_zone_policy(
        &self,
        manifest: &PluginManifest,
        min_zone_override: Option<String>,
    ) -> Result<()> {
        let snapshot = self.cloud.access.snapshot().await?;
        let mut policies: Vec<ExposurePolicy> = snapshot.policies.values().cloned().collect();
        let min_zone =
            min_zone_override.unwrap_or_else(|| manifest.network.default_min_zone.clone());
        if !snapshot.zones.iter().any(|z| z.id == min_zone) {
            return Ok(());
        }
        let key = (TargetKind::Plugin, manifest.id.clone());
        policies.retain(|p| (p.target_kind, p.target_id.clone()) != key);
        policies.push(ExposurePolicy {
            target_kind: TargetKind::Plugin,
            target_id: manifest.id.clone(),
            min_zone_id: min_zone,
            outside_ui: OutsideUi::Lock,
            mask_metadata: false,
            allow_cross_zone_write_only: manifest.network.allow_cross_zone_write_only,
        });
        let _ = self.cloud.access.save_policies(&policies).await?;
        Ok(())
    }

    pub async fn reload_all(&self) -> Result<usize> {
        let records = self.cloud.plugins.list_plugins().await?;
        let mut count = 0;
        let mut active_ids = Vec::with_capacity(records.len());
        for record in records {
            active_ids.push(record.id.clone());
            if record.enabled && !record.package_blob_hash.is_empty() {
                if self.reload_one(&record).await.is_ok() {
                    count += 1;
                }
            } else {
                self.evict_local(&record.id);
            }
        }
        if let Ok(mut guard) = self.loaded.write() {
            guard.retain(|id, _| active_ids.contains(id));
        }
        Ok(count)
    }

    pub async fn reload_plugin(&self, plugin_id: &str) -> Result<bool> {
        let Some(record) = self.cloud.plugins.get_plugin(plugin_id).await? else {
            self.evict_local(plugin_id);
            return Ok(false);
        };
        if !record.enabled || record.package_blob_hash.is_empty() {
            self.evict_local(plugin_id);
            return Ok(false);
        }
        self.reload_one(&record).await?;
        Ok(true)
    }

    async fn reload_one(&self, record: &InstalledPlugin) -> Result<()> {
        let mut file = self
            .cloud
            .blobs
            .open_blob(&record.package_blob_hash)
            .await?;
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes)
            .await
            .map_err(|error| PluginError::InvalidPackage(error.to_string()))?;
        let expected =
            (!record.package_sha256.is_empty()).then_some(record.package_sha256.as_str());
        let extracted = verify_and_extract(&bytes, expected, None)?;
        if let Some(wasm_bytes) = &extracted.wasm {
            self.wasm.warm(&record.id, &extracted.sha256, wasm_bytes)?;
        }
        self.put_loaded(record.clone(), extracted);
        Ok(())
    }

    pub fn spawn_hot_reload(&self) {
        let manager = self.clone();
        let events = self.cloud.events.clone();
        tokio::spawn(async move {
            let Ok(mut rx) = events.subscribe(CHANNEL_PLUGINS_CHANGED).await else {
                return;
            };
            while let Some(event) = rx.recv().await {
                if let Some((_, plugin_id)) = event.payload.split_once(':') {
                    let _ = manager.reload_plugin(plugin_id).await;
                } else {
                    let _ = manager.reload_all().await;
                }
            }
        });
    }

    pub fn is_loaded(&self, plugin_id: &str) -> bool {
        self.loaded
            .read()
            .ok()
            .is_some_and(|guard| guard.contains_key(plugin_id))
    }

    pub async fn load_or_get(&self, plugin_id: &str) -> Result<Arc<LoadedPlugin>> {
        if let Ok(guard) = self.loaded.read()
            && let Some(found) = guard.get(plugin_id)
        {
            return Ok(Arc::clone(found));
        }
        if self.reload_plugin(plugin_id).await?
            && let Ok(guard) = self.loaded.read()
            && let Some(found) = guard.get(plugin_id)
        {
            return Ok(Arc::clone(found));
        }
        Err(PluginError::NotFound(plugin_id.to_owned()))
    }

    pub async fn guard_for(&self, plugin_id: &str) -> Result<CapabilityGuard> {
        let loaded = self.load_or_get(plugin_id).await?;
        let grants = self.cloud.plugins.list_grants(plugin_id).await?;
        let configs = self
            .cloud
            .plugins
            .list_configs(plugin_id, "instance", "")
            .await?;
        let cfg_map: BTreeMap<String, String> = configs
            .into_iter()
            .filter(|entry| !entry.is_secret)
            .map(|entry| (entry.key, entry.value_ciphertext))
            .collect();
        let scopes = grants.into_iter().map(|g| g.scope).collect();
        Ok(CapabilityGuard::new(&loaded.manifest, scopes, &cfg_map))
    }

    pub async fn invoke(
        &self,
        plugin_id: &str,
        action: &str,
        payload: &Value,
        required_scope: Option<&str>,
        snapshot: &ZoneSnapshot,
        trust: &TrustContext,
    ) -> Result<PluginActionResponse> {
        let loaded = self.load_or_get(plugin_id).await?;
        let guard = self.guard_for(plugin_id).await?;
        guard.require_zone(snapshot, trust)?;
        if let Some(scope) = required_scope {
            guard.require_scope(scope)?;
        }
        if loaded.manifest.runtime == "http" {
            let endpoint = loaded
                .manifest
                .http_endpoint
                .as_deref()
                .ok_or_else(|| PluginError::Runtime("missing http_endpoint".to_owned()))?;
            return self
                .sidecar
                .invoke(endpoint, plugin_id, action, payload, &trust.zone_id)
                .await;
        }
        if let Some(worker_url) = self
            .sidecar
            .worker_for_zone(&loaded.manifest.network.default_min_zone)
        {
            return self
                .sidecar
                .invoke(worker_url, plugin_id, action, payload, &trust.zone_id)
                .await;
        }
        self.invoke_wasm(loaded, guard, plugin_id, action, payload)
            .await
    }

    async fn invoke_wasm(
        &self,
        loaded: Arc<LoadedPlugin>,
        guard: CapabilityGuard,
        plugin_id: &str,
        action: &str,
        payload: &Value,
    ) -> Result<PluginActionResponse> {
        if loaded.wasm.is_none() {
            return Err(PluginError::Runtime("plugin has no wasm module".to_owned()));
        }
        let bridge = HostBridge::new(self.cloud.clone(), plugin_id.to_owned(), guard);
        let wasm = self.wasm.clone();
        let pid = plugin_id.to_owned();
        let act = action.to_owned();
        let body = payload.clone();
        let data = tokio::task::spawn_blocking(move || {
            let wasm_bytes = loaded.wasm.as_deref().unwrap_or(&[]);
            wasm.call_with(WasmCall {
                plugin_id: &pid,
                sha256: &loaded.record.package_sha256,
                wasm_bytes,
                action: &act,
                payload: &body,
                fuel: DEFAULT_FUEL,
                bridge: Some(bridge),
            })
        })
        .await
        .map_err(|error| PluginError::Runtime(format!("wasm worker join: {error}")))??;
        Ok(PluginActionResponse {
            ok: true,
            message: None,
            data,
            ui: None,
        })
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

    fn put_loaded(&self, record: InstalledPlugin, extracted: ExtractedPackage) {
        let id = record.id.clone();
        let item = Arc::new(LoadedPlugin {
            record,
            manifest: extracted.manifest,
            wasm: extracted.wasm,
            files: extracted.files,
        });
        if let Ok(mut guard) = self.loaded.write() {
            guard.insert(id, item);
        }
    }

    fn evict_local(&self, plugin_id: &str) {
        self.wasm.evict(plugin_id);
        if let Ok(mut guard) = self.loaded.write() {
            guard.remove(plugin_id);
        }
    }
}
