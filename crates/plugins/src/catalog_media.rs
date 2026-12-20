use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;
use std::time::{Duration, Instant};

use bytes::Bytes;
use tokio::sync::{Mutex, OnceCell, Semaphore};

use crate::error::{PluginError, Result};
use crate::package::verify_and_extract;
use crate::registry::{RegistryClient, RegistryPackageEntry};
use crate::showcase::{RegistryMedia, preview_mime};

const TTL: Duration = Duration::from_secs(300);
const ERROR_TTL: Duration = Duration::from_secs(3);
const MAX_CACHED_ENTRIES: usize = 32;
const MAX_PENDING: usize = 32;
const MAX_PARALLEL_DOWNLOADS: usize = 3;
const MAX_PACKAGE_MEDIA: usize = 16 * 1024 * 1024;
const MAX_CACHED_BYTES: usize = 64 * 1024 * 1024;

#[derive(Clone, Debug, Eq, PartialEq, Hash)]
struct PackageKey {
    registry_id: String,
    public_key: String,
    id: String,
    version: String,
    download_url: String,
    hash: String,
    signature: String,
    media: RegistryMedia,
}

type Preview = (&'static str, Bytes);

#[derive(Debug, Default)]
struct MediaBundle {
    entries: BTreeMap<String, Preview>,
    bytes: usize,
}

type CachedResult = std::result::Result<Arc<MediaBundle>, Arc<str>>;
type Flight = Arc<OnceCell<CachedResult>>;

#[derive(Debug)]
struct Ready {
    result: CachedResult,
    expires: Instant,
    used: Instant,
    bytes: usize,
}

#[derive(Debug, Default)]
struct CacheState {
    ready: HashMap<PackageKey, Ready>,
    pending: HashMap<PackageKey, Flight>,
    bytes: usize,
}

impl CacheState {
    fn prune(&mut self, now: Instant) {
        self.ready.retain(|_, entry| {
            if entry.expires <= now {
                self.bytes -= entry.bytes;
                false
            } else {
                true
            }
        });
    }

    fn remember(&mut self, key: PackageKey, result: CachedResult) {
        let now = Instant::now();
        self.prune(now);
        let bytes = result.as_ref().map_or(0, |bundle| bundle.bytes);
        let expires = now + if result.is_ok() { TTL } else { ERROR_TTL };
        while self.ready.len() >= MAX_CACHED_ENTRIES || self.bytes + bytes > MAX_CACHED_BYTES {
            let Some(key) = self
                .ready
                .iter()
                .min_by_key(|(_, entry)| entry.used)
                .map(|(key, _)| key.clone())
            else {
                break;
            };
            if let Some(entry) = self.ready.remove(&key) {
                self.bytes -= entry.bytes;
            }
        }
        self.bytes += bytes;
        self.ready.insert(
            key,
            Ready {
                result,
                expires,
                used: now,
                bytes,
            },
        );
    }
}

#[derive(Debug)]
pub(crate) struct CatalogMediaCache {
    state: Mutex<CacheState>,
    downloads: Arc<Semaphore>,
}

impl Default for CatalogMediaCache {
    fn default() -> Self {
        Self {
            state: Mutex::new(CacheState::default()),
            downloads: Arc::new(Semaphore::new(MAX_PARALLEL_DOWNLOADS)),
        }
    }
}

impl CatalogMediaCache {
    pub(crate) async fn get(
        &self,
        client: &RegistryClient,
        registry_id: &str,
        public_key: &str,
        entry: &RegistryPackageEntry,
        asset: &str,
    ) -> Result<Option<Preview>> {
        let public_key = public_key.trim();
        let Some(media) = entry
            .media
            .as_ref()
            .filter(|media| requested_mime(media, asset).is_some())
        else {
            return Ok(None);
        };
        if public_key.len() != 64
            || entry.sha256.trim().len() != 64
            || entry.signature_ed25519.trim().len() != 128
            || entry.id.len() > 64
            || entry.version.len() > 32
            || entry.download_url.len() > 2048
        {
            return Ok(None);
        }
        let key = PackageKey {
            registry_id: registry_id.to_owned(),
            public_key: public_key.to_owned(),
            id: entry.id.clone(),
            version: entry.version.clone(),
            download_url: entry.download_url.clone(),
            hash: entry.sha256.clone(),
            signature: entry.signature_ed25519.clone(),
            media: RegistryMedia {
                icon: media
                    .icon
                    .clone()
                    .filter(|path| preview_mime(path).is_some()),
                screenshots: media
                    .screenshots
                    .iter()
                    .take(10)
                    .map(|path| {
                        if preview_mime(path).is_some() {
                            path.clone()
                        } else {
                            String::new()
                        }
                    })
                    .collect(),
                video: media
                    .video
                    .clone()
                    .filter(|path| preview_mime(path).is_some()),
            },
        };
        let flight = {
            let now = Instant::now();
            let mut state = self.state.lock().await;
            state.prune(now);
            if let Some(cached) = state.ready.get_mut(&key) {
                cached.used = now;
                return answer(&cached.result, asset);
            }
            state
                .pending
                .retain(|_, active| Arc::strong_count(active) > 1);
            if let Some(active) = state.pending.get(&key) {
                active.clone()
            } else {
                if state.pending.len() >= MAX_PENDING {
                    return Err(PluginError::Runtime(
                        "too many pending catalog media packages".to_owned(),
                    ));
                }
                let active = Arc::new(OnceCell::new());
                state.pending.insert(key.clone(), active.clone());
                active
            }
        };
        let result = flight
            .get_or_init(|| async {
                self.load(client, key.clone())
                    .await
                    .map(Arc::new)
                    .map_err(|error| Arc::from(error.to_string()))
            })
            .await;
        let mut state = self.state.lock().await;
        if state
            .pending
            .get(&key)
            .is_some_and(|active| Arc::ptr_eq(active, &flight))
        {
            state.pending.remove(&key);
            state.remember(key, result.clone());
        }
        answer(result, asset)
    }

    async fn load(&self, client: &RegistryClient, key: PackageKey) -> Result<MediaBundle> {
        let permit = self
            .downloads
            .clone()
            .acquire_owned()
            .await
            .map_err(|error| PluginError::Runtime(error.to_string()))?;
        let bytes = client.download_package(&key.download_url).await?;
        tokio::task::spawn_blocking(move || {
            let _permit = permit;
            select_media(&bytes, &key)
        })
        .await
        .map_err(|error| PluginError::Runtime(error.to_string()))?
    }
}

fn answer(result: &CachedResult, asset: &str) -> Result<Option<Preview>> {
    result
        .as_ref()
        .map(|bundle| bundle.entries.get(asset).cloned())
        .map_err(|error| PluginError::Runtime(error.to_string()))
}

fn requested_mime(media: &RegistryMedia, asset: &str) -> Option<&'static str> {
    let mime = preview_mime(media.path(asset)?)?;
    ((asset == "video") == mime.starts_with("video/")).then_some(mime)
}

fn select_media(bytes: &[u8], key: &PackageKey) -> Result<MediaBundle> {
    let mut pkg = verify_and_extract(
        bytes,
        Some(&key.hash),
        Some((&key.public_key, &key.signature)),
    )?;
    if pkg.manifest.id != key.id || pkg.manifest.version != key.version {
        return Err(PluginError::InvalidPackage(
            "catalog preview package differs from the index".to_owned(),
        ));
    }
    let mut selected = MediaBundle::default();
    let mut assets = BTreeMap::<&str, Bytes>::new();
    let labels = ["logo".to_owned(), "video".to_owned()]
        .into_iter()
        .chain((0..key.media.screenshots.len().min(10)).map(|index| format!("screenshot-{index}")));
    for label in labels {
        let (Some(path), Some(mime)) = (key.media.path(&label), requested_mime(&key.media, &label))
        else {
            continue;
        };
        let declared = match label.as_str() {
            "logo" => pkg.manifest.icon.as_deref() == Some(path),
            "video" => pkg.manifest.video.as_deref() == Some(path),
            _ => pkg.manifest.screenshots.iter().any(|asset| asset == path),
        };
        if !declared {
            continue;
        }
        let bytes = if let Some(bytes) = assets.get(path) {
            bytes.clone()
        } else {
            let Some(data) = pkg.files.remove(path) else {
                continue;
            };
            if data.len() > MAX_PACKAGE_MEDIA.saturating_sub(selected.bytes) {
                continue;
            }
            let bytes = Bytes::from(data);
            selected.bytes += bytes.len();
            assets.insert(path, bytes.clone());
            bytes
        };
        selected.entries.insert(label, (mime, bytes));
    }
    Ok(selected)
}
