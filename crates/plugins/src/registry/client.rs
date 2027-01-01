use reqwest::{Response, StatusCode};
use serde::Deserialize;

use super::transport::{Transport, failed, read_limited, require_success};
use super::withdrawn::is_too_much;
use super::{RegistryIndex, RegistryPackageEntry, RegistryToken, authors};
use crate::artwork::{self, Artwork, Role};
use crate::error::{PluginError, Result};
use crate::ids::is_free_id;
use crate::package::{require_public_key, sanitize_entry_path, verify_signature};

const MAX_INDEX_BYTES: u64 = 2 * 1024 * 1024;
const MAX_SIGNATURE_BYTES: u64 = 1024;
const MAX_PACKAGE_BYTES: u64 = crate::package::MAX_PACKAGE_COMPRESSED as u64;

#[derive(Clone, Debug)]
pub enum FetchIndexResult {
    NotModified,
    Updated { etag: String, index: RegistryIndex },
}

#[derive(Deserialize)]
#[serde(untagged)]
enum IndexPayload {
    Envelope(RegistryIndex),
    List(Vec<RegistryPackageEntry>),
}

#[derive(Clone, Debug)]
pub struct RegistryClient {
    transport: Transport,
}

impl RegistryClient {
    pub fn new(origin: acloud_outbound::Client, public: acloud_outbound::Client) -> Self {
        Self {
            transport: Transport {
                origin,
                public,
                token: None,
            },
        }
    }

    #[must_use]
    pub fn carrying(&self, token: Option<RegistryToken>) -> Self {
        Self {
            transport: Transport {
                token,
                ..self.transport.clone()
            },
        }
    }

    pub async fn fetch_index_if_changed(
        &self,
        url: &str,
        public_key_ed25519: &str,
        previous_etag: Option<&str>,
    ) -> Result<FetchIndexResult> {
        let key = public_key_ed25519.trim();
        require_public_key(key)?;
        let etag = previous_etag.filter(|value| !value.trim().is_empty());
        let response = self.transport.get(url, url, etag).await?;
        if response.status() == StatusCode::NOT_MODIFIED {
            return etag
                .map(|_| FetchIndexResult::NotModified)
                .ok_or_else(|| failed("the registry sent no list of apps"));
        }
        require_success(&response)?;
        let etag = header(&response, "etag").unwrap_or_default();
        let sig_header = header(&response, "x-acloud-signature");
        let bytes = read_limited(response, MAX_INDEX_BYTES, "the registry index").await?;
        let signature = match sig_header {
            Some(signature) => signature,
            None => self.fetch_sidecar_signature(url).await?,
        };
        verify_signature(&bytes, key, &signature)?;
        Ok(FetchIndexResult::Updated {
            etag,
            index: parsed(&bytes)?,
        })
    }

    async fn fetch_sidecar_signature(&self, index_url: &str) -> Result<String> {
        let sig_url = format!("{index_url}.sig");
        let response = self.transport.file(index_url, &sig_url).await?;
        let bytes = read_limited(response, MAX_SIGNATURE_BYTES, "the index signature").await?;
        String::from_utf8(bytes)
            .map(|text| text.trim().to_owned())
            .map_err(|_| failed("the index signature is not text"))
    }

    pub async fn fetch_artwork(
        &self,
        index_url: &str,
        entry: &RegistryPackageEntry,
        role: Role,
        file: &Artwork,
    ) -> Result<Vec<u8>> {
        let url = artwork_url(index_url, entry, &file.path)?;
        let response = self.transport.file(index_url, url.as_str()).await?;
        let bytes = read_limited(response, file.size, &file.path).await?;
        artwork::verify(role, file, &bytes)?;
        Ok(bytes)
    }

    pub async fn download_package(&self, index_url: &str, url: &str) -> Result<Vec<u8>> {
        let response = self.transport.file(index_url, url).await?;
        read_limited(response, MAX_PACKAGE_BYTES, "the package").await
    }
}

fn header(response: &Response, name: &str) -> Option<String> {
    let value = response.headers().get(name)?.to_str().ok()?;
    Some(value.to_owned())
}

fn parsed(bytes: &[u8]) -> Result<RegistryIndex> {
    let payload: IndexPayload = serde_json::from_slice(bytes)
        .map_err(|_| PluginError::InvalidPackage("the registry index is not readable".into()))?;
    Ok(match payload {
        IndexPayload::Envelope(index) if is_too_much(&index.withdrawn) => {
            return Err(failed("the registry index withdraws too much at once"));
        }
        IndexPayload::Envelope(index) if authors::is_too_much(&index.key_changes) => {
            return Err(failed("the registry index changes too many keys at once"));
        }
        IndexPayload::Envelope(index) => index,
        IndexPayload::List(packages) => RegistryIndex {
            packages,
            ..RegistryIndex::default()
        },
    })
}

fn artwork_url(index_url: &str, entry: &RegistryPackageEntry, path: &str) -> Result<url::Url> {
    let plain = |part: &str| !part.contains(['?', '#', '%', '\\']);
    let is_safe = is_free_id(&entry.id)
        && plain(&entry.version)
        && !entry.version.contains('/')
        && entry.version != ".."
        && plain(path)
        && sanitize_entry_path(path)? == path;
    if !is_safe {
        return Err(PluginError::InvalidPackage(format!(
            "{path} is not a plain path"
        )));
    }
    url::Url::parse(index_url)
        .and_then(|base| base.join(&format!("{}/{}/{path}", entry.id, entry.version)))
        .map_err(|_| failed("an address of the registry is not a valid URL"))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::parsed;

    #[test]
    fn a_withdrawal_that_cannot_be_read_is_never_passed_over() {
        let good = json!({ "id": "mail", "versions": "all", "action": "stop" });
        let index = |withdrawn| json!({ "packages": [], "withdrawn": withdrawn }).to_string();

        assert!(parsed(index(json!([good])).as_bytes()).is_ok());
        let unreadable = json!([good, { "id": "mail", "action": "stop" }]);
        assert!(parsed(index(unreadable).as_bytes()).is_err());
    }
}
