use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RegistryPackageEntry {
    pub id: String,
    pub name: String,
    pub version: String,
    #[serde(default)]
    pub description: String,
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
pub use client::RegistryClient;

#[cfg(feature = "runtime")]
mod client {
    use super::RegistryPackageEntry;
    use std::time::Duration;

    use crate::error::{PluginError, Result};
    use crate::package::verify_signature;

    const TIMEOUT: Duration = Duration::from_secs(20);
    const MAX_INDEX_BYTES: usize = 2 * 1024 * 1024;
    const MAX_PACKAGE_BYTES: usize = 16 * 1024 * 1024;

    #[derive(Clone, Debug)]
    pub struct RegistryClient {
        client: reqwest::Client,
    }

    impl RegistryClient {
        pub fn new() -> Result<Self> {
            let client = reqwest::Client::builder()
                .timeout(TIMEOUT)
                .redirect(reqwest::redirect::Policy::none())
                .user_agent("a.cloud-store")
                .build()
                .map_err(|error| PluginError::Runtime(error.to_string()))?;
            Ok(Self { client })
        }

        pub async fn fetch_index(
            &self,
            url: &str,
            public_key_ed25519: &str,
        ) -> Result<(String, Vec<RegistryPackageEntry>)> {
            let response = self
                .client
                .get(url)
                .send()
                .await
                .map_err(|error| PluginError::Runtime(error.to_string()))?;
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
            if let Some(sig) = sig_header
                && !public_key_ed25519.trim().is_empty()
            {
                verify_signature(&bytes, public_key_ed25519, &sig)?;
            }
            let entries: Vec<RegistryPackageEntry> = serde_json::from_slice(&bytes)
                .map_err(|error| PluginError::InvalidPackage(error.to_string()))?;
            Ok((etag, entries))
        }

        pub async fn download_package(&self, url: &str) -> Result<Vec<u8>> {
            let response = self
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
            let bytes = response
                .bytes()
                .await
                .map_err(|error| PluginError::Runtime(error.to_string()))?;
            if bytes.len() > MAX_PACKAGE_BYTES {
                return Err(PluginError::InvalidPackage(
                    "downloaded package exceeds 16 MiB limit".to_owned(),
                ));
            }
            Ok(bytes.to_vec())
        }
    }
}
