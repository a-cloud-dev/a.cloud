use std::collections::HashMap;
use std::hash::Hash;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError, Weak};

use image::{ImageReader, Limits};
use tokio::sync::{OwnedSemaphorePermit, Semaphore};

use crate::picture::webp;
use crate::{Kind, MAX_SOURCE_BYTES, RenderError, available, render_in_child};

const MAX_PIXELS: u64 = 50_000_000;
const MAX_DECODE_ALLOCATION: u64 = 1024 * 1024 * 1024;
const MAX_SIDE: u32 = 20_000;
const PER_VISITOR: usize = 2;
const PICTURES: [&str; 6] = [
    "image/jpeg",
    "image/png",
    "image/webp",
    "image/gif",
    "image/bmp",
    "image/tiff",
];

#[derive(Debug, thiserror::Error)]
pub enum ThumbnailError {
    #[error("the source is not an image that can be thumbnailed")]
    Unsupported,
    #[error("the thumbnail could not be stored")]
    Storage(#[from] std::io::Error),
    #[error("a background worker stopped")]
    WorkerStopped,
    #[error("the document could not be rendered")]
    Render(#[from] RenderError),
}

#[derive(Debug, thiserror::Error)]
pub enum NoThumbnail<E> {
    #[error("the source could not be read")]
    Source(E),
    #[error(transparent)]
    Drawing(#[from] ThumbnailError),
}

#[derive(Clone, PartialEq, Eq, Hash)]
pub enum Visitor {
    Person(i64),
    Address(String),
}

pub struct Wanted<'a> {
    pub visitor: Visitor,
    pub content: &'a str,
    pub mime: &'a str,
    pub size: u32,
    pub is_remote: bool,
}

pub fn can_thumbnail(mime: &str, size: i64) -> bool {
    let is_small = u64::try_from(size).is_ok_and(|bytes| bytes <= MAX_SOURCE_BYTES);
    is_small && (PICTURES.contains(&mime) || Kind::of_mime(mime).is_some() && available())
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

    pub async fn get<S, E>(
        &self,
        wanted: Wanted<'_>,
        source: impl Future<Output = Result<S, E>> + Send,
    ) -> Result<Vec<u8>, NoThumbnail<E>>
    where
        S: AsRef<Path> + Send + Sync + 'static,
    {
        let cached = self.path_for(wanted.content, wanted.size);
        if let Some(bytes) = read_if_present(&cached).await? {
            return Ok(bytes);
        }
        let is_shared = wanted.is_remote || matches!(wanted.visitor, Visitor::Address(_));
        let _share = if is_shared {
            Some(turn(&self.visitors, wanted.visitor, PER_VISITOR).await?)
        } else {
            None
        };
        let picture = format!("{}_{}", wanted.content, wanted.size);
        let _alone = turn(&self.renders, picture, 1).await?;
        if let Some(bytes) = read_if_present(&cached).await? {
            return Ok(bytes);
        }
        let source = source.await.map_err(NoThumbnail::Source)?;
        let kind = Kind::of_mime(wanted.mime);
        Ok(self.draw(source, &cached, wanted.size, kind).await?)
    }

    pub async fn kept(
        &self,
        content: &str,
        size: u32,
        draw: impl Future<Output = Option<Vec<u8>>> + Send,
    ) -> Option<Vec<u8>> {
        let cached = self.path_for(content, size);
        if let Ok(Some(bytes)) = read_if_present(&cached).await {
            return Some(bytes);
        }
        let picture = format!("{content}_{size}");
        let _alone = turn(&self.renders, picture, 1).await.ok()?;
        if let Ok(Some(bytes)) = read_if_present(&cached).await {
            return Some(bytes);
        }
        let bytes = draw.await?;
        let _unkept = store(&cached, &bytes).await;
        Some(bytes)
    }

    fn path_for(&self, blob_hash: &str, size: u32) -> PathBuf {
        let shard = blob_hash.get(..2).unwrap_or("00");
        self.root
            .join(shard)
            .join(format!("{blob_hash}_{size}.webp"))
    }

    async fn draw(
        &self,
        source: impl AsRef<Path> + Send + Sync + 'static,
        cached: &Path,
        size: u32,
        kind: Option<Kind>,
    ) -> Result<Vec<u8>, ThumbnailError> {
        let permit = Arc::clone(&self.permits)
            .acquire_owned()
            .await
            .map_err(|_| ThumbnailError::WorkerStopped)?;
        let bytes = match kind {
            Some(kind) => render_in_child(kind, source.as_ref(), size).await?,
            None => holding(permit, move || render(source.as_ref(), size)).await??,
        };
        store(cached, &bytes).await?;

        Ok(bytes)
    }
}

async fn holding<T: Send + 'static>(
    permit: OwnedSemaphorePermit,
    work: impl FnOnce() -> T + Send + 'static,
) -> Result<T, ThumbnailError> {
    let worker = tokio::task::spawn_blocking(move || {
        let _permit = permit;
        work()
    });
    worker.await.map_err(|_| ThumbnailError::WorkerStopped)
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

async fn read_if_present(path: &Path) -> Result<Option<Vec<u8>>, ThumbnailError> {
    match tokio::fs::read(path).await {
        Ok(bytes) => Ok(Some(bytes)),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error.into()),
    }
}

async fn store(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        tokio::fs::create_dir_all(parent).await?;
    }
    let staging = path.with_extension(format!("{}.tmp", rand::random::<u64>()));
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
    webp(decoded, size).map_err(|_| ThumbnailError::Unsupported)
}

fn open(source: &Path) -> Result<ImageReader<std::io::BufReader<std::fs::File>>, ThumbnailError> {
    ImageReader::open(source)?
        .with_guessed_format()
        .map_err(ThumbnailError::Storage)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn documents_are_only_offered_a_thumbnail_when_a_renderer_exists() {
        assert_eq!(can_thumbnail("text/plain", 10), available());
        assert!(can_thumbnail("image/png", 10));
        assert!(!can_thumbnail("image/png", i64::MAX));
    }

    #[tokio::test]
    async fn a_picture_keeps_its_place_when_the_visitor_leaves() {
        let permits = Arc::new(Semaphore::new(1));
        let permit = Arc::clone(&permits).acquire_owned().await.expect("place");
        let (begun, has_begun) = tokio::sync::oneshot::channel();
        let (finish, is_finished) = std::sync::mpsc::channel::<()>();
        let visit = tokio::spawn(holding(permit, move || {
            let _ = begun.send(());
            let _ = is_finished.recv();
        }));
        has_begun.await.expect("begun");

        visit.abort();
        assert!(visit.await.is_err());
        assert_eq!(permits.available_permits(), 0);

        drop(finish);
        let _free = permits.acquire().await.expect("free again");
    }

    #[tokio::test]
    async fn a_picture_is_drawn_once_for_its_content_and_size() {
        let folder = tempfile::tempdir().expect("folder");
        let thumbnails = Thumbnails::new(folder.path().to_owned());

        let first = thumbnails.kept("abc", 1024, async { Some(vec![1]) }).await;
        let again = thumbnails.kept("abc", 1024, async { Some(vec![2]) }).await;
        let smaller = thumbnails.kept("abc", 256, async { Some(vec![3]) }).await;

        assert_eq!((first, again, smaller), (Some(vec![1]), Some(vec![1]), Some(vec![3])));
    }
}
