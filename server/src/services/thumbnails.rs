use std::collections::HashMap;
use std::hash::Hash;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError, Weak};

use acloud_files::blobs::{Backend, Blobs};
use image::codecs::webp::WebPEncoder;
use image::imageops::FilterType;
use image::{ExtendedColorType, ImageEncoder, ImageReader, Limits};
use tokio::sync::{OwnedSemaphorePermit, Semaphore};

use crate::support::render::{Kind, RenderError, render_in_child};

const MAX_PIXELS: u64 = 50_000_000;
const MAX_SOURCE_BYTES: u64 = 64 * 1024 * 1024;
const MAX_DECODE_ALLOCATION: u64 = 1024 * 1024 * 1024;
const MAX_SIDE: u32 = 20_000;
const PER_VISITOR: usize = 2;

#[derive(Debug, thiserror::Error)]
pub enum ThumbnailError {
    #[error("the source is not an image that can be thumbnailed")]
    Unsupported,
    #[error("the thumbnail could not be stored")]
    Storage(#[from] std::io::Error),
    #[error(transparent)]
    Source(#[from] acloud_base::Error),
    #[error("a background worker stopped")]
    WorkerStopped,
    #[error("the document could not be rendered")]
    Render(#[from] RenderError),
}

#[derive(Clone, PartialEq, Eq, Hash)]
pub enum Visitor {
    Person(i64),
    Address(String),
}

type Turns<K> = Mutex<HashMap<K, Weak<Semaphore>>>;

pub struct Thumbnails {
    root: PathBuf,
    permits: Arc<Semaphore>,
    renders: Turns<String>,
    visitors: Turns<Visitor>,
}

impl Thumbnails {
    pub fn new(root: PathBuf) -> Self {
        let workers = std::thread::available_parallelism()
            .map_or(1, usize::from)
            .saturating_sub(1)
            .max(1);
        Self {
            root,
            permits: Arc::new(Semaphore::new(workers)),
            renders: Mutex::default(),
            visitors: Mutex::default(),
        }
    }

    pub async fn get(
        &self,
        visitor: Visitor,
        (blobs, blob_hash): (&Blobs, &str),
        size: u32,
        mime: &str,
    ) -> Result<Vec<u8>, ThumbnailError> {
        let cached = self.path_for(blob_hash, size);
        if let Some(bytes) = read_if_present(&cached).await? {
            return Ok(bytes);
        }
        let _share = match blobs.backend() {
            Backend::S3 => Some(turn(&self.visitors, visitor, PER_VISITOR).await?),
            Backend::Local => None,
        };
        let _alone = turn(&self.renders, format!("{blob_hash}_{size}"), 1).await?;
        self.render_once((blobs, blob_hash), &cached, size, Kind::of_mime(mime))
            .await
    }

    fn path_for(&self, blob_hash: &str, size: u32) -> PathBuf {
        let shard = blob_hash.get(..2).unwrap_or("00");
        self.root
            .join(shard)
            .join(format!("{blob_hash}_{size}.webp"))
    }

    async fn render_once(
        &self,
        (blobs, blob_hash): (&Blobs, &str),
        cached: &Path,
        size: u32,
        kind: Option<Kind>,
    ) -> Result<Vec<u8>, ThumbnailError> {
        if let Some(bytes) = read_if_present(cached).await? {
            return Ok(bytes);
        }
        let source = blobs.local(blob_hash).await?;
        let _permit = Arc::clone(&self.permits)
            .acquire_owned()
            .await
            .map_err(|_| ThumbnailError::WorkerStopped)?;
        let bytes = match kind {
            Some(kind) => render_in_child(kind, &source, size).await?,
            None => tokio::task::spawn_blocking(move || render(&source, size))
                .await
                .map_err(|_| ThumbnailError::WorkerStopped)??,
        };
        store(cached, &bytes).await?;

        Ok(bytes)
    }
}

async fn turn<K: Eq + Hash>(
    turns: &Turns<K>,
    key: K,
    places: usize,
) -> Result<OwnedSemaphorePermit, ThumbnailError> {
    let semaphore = {
        let mut turns = turns.lock().unwrap_or_else(PoisonError::into_inner);
        turns.retain(|_, turn| turn.strong_count() > 0);
        let known = turns.get(&key).and_then(Weak::upgrade);
        known.unwrap_or_else(|| {
            let fresh = Arc::new(Semaphore::new(places));
            turns.insert(key, Arc::downgrade(&fresh));
            fresh
        })
    };
    let place = semaphore.acquire_owned().await;
    place.map_err(|_| ThumbnailError::WorkerStopped)
}

async fn read_if_present(path: &Path) -> std::io::Result<Option<Vec<u8>>> {
    match tokio::fs::read(path).await {
        Ok(bytes) => Ok(Some(bytes)),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

async fn store(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        tokio::fs::create_dir_all(parent).await?;
    }
    let staging = path.with_extension(format!("{}.tmp", laravel::str::random(12)));
    tokio::fs::write(&staging, bytes).await?;
    tokio::fs::rename(&staging, path).await
}

fn render(source: &Path, size: u32) -> Result<Vec<u8>, ThumbnailError> {
    let length = std::fs::metadata(source)?.len();
    if length > MAX_SOURCE_BYTES {
        return Err(ThumbnailError::Unsupported);
    }
    let (width, height) = open(source)?
        .into_dimensions()
        .map_err(|_| ThumbnailError::Unsupported)?;
    if u64::from(width) * u64::from(height) > MAX_PIXELS {
        return Err(ThumbnailError::Unsupported);
    }
    let mut reader = open(source)?;
    let mut limits = Limits::default();
    limits.max_image_width = Some(MAX_SIDE);
    limits.max_image_height = Some(MAX_SIDE);
    limits.max_alloc = Some(MAX_DECODE_ALLOCATION);
    reader.limits(limits);
    let decoded = reader.decode().map_err(|_| ThumbnailError::Unsupported)?;
    let fitted = if width <= size && height <= size {
        decoded
    } else {
        decoded.resize(size, size, FilterType::Triangle)
    };
    let pixels = fitted.to_rgba8();
    let mut out = Vec::new();
    WebPEncoder::new_lossless(&mut out)
        .write_image(
            &pixels,
            pixels.width(),
            pixels.height(),
            ExtendedColorType::Rgba8,
        )
        .map_err(|_| ThumbnailError::Unsupported)?;

    Ok(out)
}

fn open(source: &Path) -> Result<ImageReader<std::io::BufReader<std::fs::File>>, ThumbnailError> {
    ImageReader::open(source)?
        .with_guessed_format()
        .map_err(ThumbnailError::Storage)
}
