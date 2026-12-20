use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::showcase::{PluginRelease, RegistryMedia};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RegistryPackageEntry {
    pub id: String,
    pub name: String,
    pub version: String,
    #[serde(default)]
    pub description: String,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub descriptions: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub changelog: Vec<PluginRelease>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub media: Option<RegistryMedia>,
    #[serde(default)]
    pub author: String,
    #[serde(default = "default_cat")]
    pub category: String,
    #[serde(default = "default_rt")]
    pub runtime: String,
    #[serde(default = "default_zone")]
    pub min_zone: String,
    #[serde(default)]
    pub depends_on: Vec<String>,
    #[serde(default)]
    pub scopes: Vec<String>,
    #[serde(default)]
    pub http_hosts: Vec<String>,
    #[serde(default)]
    pub icon_url: Option<String>,
    #[serde(default)]
    pub screenshots: Vec<String>,
    #[serde(default)]
    pub video_url: Option<String>,
    #[serde(default)]
    pub readme_url: Option<String>,
    #[serde(default)]
    pub home_url: Option<String>,
    pub download_url: String,
    pub sha256: String,
    pub signature_ed25519: String,
}

fn default_cat() -> String {
    "productivity".to_owned()
}

fn default_rt() -> String {
    "wasm".to_owned()
}

fn default_zone() -> String {
    "vpn".to_owned()
}

#[cfg(feature = "runtime")]
pub use client::{FetchIndexResult, RegistryClient};

#[cfg(feature = "runtime")]
mod client {
    use super::RegistryPackageEntry;
    use std::sync::Arc;
    use std::time::Duration;

    use crate::catalog_media::CatalogMediaCache;

    use reqwest::StatusCode;
    use serde::Deserialize;

    use crate::error::{PluginError, Result};
    use crate::package::verify_signature;

    const TIMEOUT: Duration = Duration::from_secs(20);
    const MAX_INDEX_BYTES: usize = 2 * 1024 * 1024;
    const MAX_TEXT_BYTES: usize = 512 * 1024;
    const MAX_PACKAGE_BYTES: usize = 16 * 1024 * 1024;

    #[derive(Clone, Debug)]
    pub enum FetchIndexResult {
        NotModified,
        Updated {
            etag: String,
            entries: Vec<RegistryPackageEntry>,
        },
    }

    #[derive(Deserialize)]
    #[serde(untagged)]
    enum IndexPayload {
        Envelope { packages: Vec<RegistryPackageEntry> },
        List(Vec<RegistryPackageEntry>),
    }

    #[derive(Clone, Debug)]
    pub struct RegistryClient {
        client: reqwest::Client,
        media: Arc<CatalogMediaCache>,
    }

    impl RegistryClient {
        pub fn new() -> Result<Self> {
            let client = reqwest::Client::builder()
                .timeout(TIMEOUT)
                .redirect(reqwest::redirect::Policy::limited(3))
                .user_agent("a.cloud-store")
                .build()
                .map_err(|error| PluginError::Runtime(error.to_string()))?;
            Ok(Self {
                client,
                media: Arc::new(CatalogMediaCache::default()),
            })
        }

        pub async fn fetch_index(
            &self,
            url: &str,
            public_key_ed25519: &str,
        ) -> Result<(String, Vec<RegistryPackageEntry>)> {
            match self
                .fetch_index_if_changed(url, public_key_ed25519, None)
                .await?
            {
                FetchIndexResult::Updated { etag, entries } => Ok((etag, entries)),
                FetchIndexResult::NotModified => Ok((String::new(), Vec::new())),
            }
        }

        pub async fn fetch_index_if_changed(
            &self,
            url: &str,
            public_key_ed25519: &str,
            previous_etag: Option<&str>,
        ) -> Result<FetchIndexResult> {
            let mut request = self.client.get(url);
            if let Some(etag) = previous_etag.filter(|value| !value.trim().is_empty()) {
                request = request.header("if-none-match", etag);
            }
            let response = request
                .send()
                .await
                .map_err(|error| PluginError::Runtime(error.to_string()))?;
            if response.status() == StatusCode::NOT_MODIFIED {
                return Ok(FetchIndexResult::NotModified);
            }
            if !response.status().is_success() {
                return Err(PluginError::Runtime(format!(
                    "registry returned HTTP {}",
                    response.status()
                )));
            }
            let etag = response
                .headers()
                .get("etag")
                .and_then(|v| v.to_str().ok())
                .unwrap_or_default()
                .to_owned();
            let sig_header = response
                .headers()
                .get("x-acloud-signature")
                .and_then(|v| v.to_str().ok())
                .map(str::to_owned);
            let bytes = response
                .bytes()
                .await
                .map_err(|error| PluginError::Runtime(error.to_string()))?;
            if bytes.len() > MAX_INDEX_BYTES {
                return Err(PluginError::Runtime("registry index too large".to_owned()));
            }
            let key = public_key_ed25519.trim();
            if !key.is_empty() {
                let signature = match sig_header {
                    Some(sig) => sig,
                    None => self.fetch_sidecar_signature(url).await?,
                };
                verify_signature(&bytes, key, &signature)?;
            }
            let payload: IndexPayload = serde_json::from_slice(&bytes)
                .map_err(|error| PluginError::InvalidPackage(error.to_string()))?;
            let entries = match payload {
                IndexPayload::Envelope { packages } | IndexPayload::List(packages) => packages,
            };
            Ok(FetchIndexResult::Updated { etag, entries })
        }

        async fn fetch_sidecar_signature(&self, index_url: &str) -> Result<String> {
            let sig_url = format!("{index_url}.sig");
            let response = self
                .client
                .get(&sig_url)
                .send()
                .await
                .map_err(|error| PluginError::InvalidSignature(error.to_string()))?;
            if !response.status().is_success() {
                return Err(PluginError::InvalidSignature(format!(
                    "missing index signature at {sig_url} (HTTP {})",
                    response.status()
                )));
            }
            let text = response
                .text()
                .await
                .map_err(|error| PluginError::InvalidSignature(error.to_string()))?;
            Ok(text.trim().to_owned())
        }

        pub async fn fetch_text(&self, url: &str) -> Result<String> {
            let response = self
                .client
                .get(url)
                .send()
                .await
                .map_err(|error| PluginError::Runtime(error.to_string()))?;
            if !response.status().is_success() {
                return Err(PluginError::Runtime(format!(
                    "text fetch failed with HTTP {}",
                    response.status()
                )));
            }
            let bytes = response
                .bytes()
                .await
                .map_err(|error| PluginError::Runtime(error.to_string()))?;
            if bytes.len() > MAX_TEXT_BYTES {
                return Err(PluginError::InvalidPackage(
                    "remote text exceeds 512 KiB limit".to_owned(),
                ));
            }
            String::from_utf8(bytes.to_vec())
                .map_err(|error| PluginError::InvalidPackage(error.to_string()))
        }

        pub async fn catalog_media(
            &self,
            registry_id: &str,
            public_key: &str,
            entry: &RegistryPackageEntry,
            asset: &str,
        ) -> Result<Option<(&'static str, bytes::Bytes)>> {
            self.media
                .get(self, registry_id, public_key, entry, asset)
                .await
        }

        pub async fn download_package(&self, url: &str) -> Result<Vec<u8>> {
            let mut response = self
                .client
                .get(url)
                .send()
                .await
                .map_err(|error| PluginError::Runtime(error.to_string()))?;
            if !response.status().is_success() {
                return Err(PluginError::Runtime(format!(
                    "package download failed with HTTP {}",
                    response.status()
                )));
            }
            let too_large = || {
                PluginError::InvalidPackage("downloaded package exceeds 16 MiB limit".to_owned())
            };
            if response
                .content_length()
                .is_some_and(|len| len > MAX_PACKAGE_BYTES as u64)
            {
                return Err(too_large());
            }
            let mut bytes = Vec::new();
            while let Some(chunk) = response
                .chunk()
                .await
                .map_err(|error| PluginError::Runtime(error.to_string()))?
            {
                if chunk.len() > MAX_PACKAGE_BYTES.saturating_sub(bytes.len()) {
                    return Err(too_large());
                }
                bytes.extend_from_slice(&chunk);
            }
            Ok(bytes)
        }
    }
}
