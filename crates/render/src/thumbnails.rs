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
const MEGAPIXELS_AT_ONCE: u32 = 100;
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
    memory: Arc<Semaphore>,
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
            memory: Arc::new(Semaphore::new(MEGAPIXELS_AT_ONCE as usize)),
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
        let bytes = match kind {
            Some(kind) => {
                let _place = self.place().await?;
                render_in_child(kind, source.as_ref(), size).await?
            }
            None => self.picture(source, size).await?,
        };
        store(cached, &bytes).await?;

        Ok(bytes)
    }

    async fn place(&self) -> Result<OwnedSemaphorePermit, ThumbnailError> {
        Arc::clone(&self.permits)
            .acquire_owned()
            .await
            .map_err(|_| ThumbnailError::WorkerStopped)
    }

    async fn picture(
        &self,
        source: impl AsRef<Path> + Send + Sync + 'static,
        size: u32,
    ) -> Result<Vec<u8>, ThumbnailError> {
        let source = Arc::new(source);
        let measured = Arc::clone(&source);
        let megapixels =
            holding(self.place().await?, move || measure((*measured).as_ref())).await??;
        let memory = Arc::clone(&self.memory)
            .acquire_many_owned(megapixels)
            .await
            .map_err(|_| ThumbnailError::WorkerStopped)?;
        let place = self.place().await?;
        holding((place, memory), move || render((*source).as_ref(), size)).await?
    }
}

async fn holding<T: Send + 'static, P: Send + 'static>(
    permit: P,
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

fn measure(source: &Path) -> Result<u32, ThumbnailError> {
    let length = std::fs::metadata(source)?.len();
    if length > MAX_SOURCE_BYTES {
        return Err(ThumbnailError::Unsupported);
    }
    let (width, height) = open(source)?
        .into_dimensions()
        .map_err(|_| ThumbnailError::Unsupported)?;
    let pixels = u64::from(width) * u64::from(height);
    if pixels > MAX_PIXELS {
        return Err(ThumbnailError::Unsupported);
    }
    let megapixels = pixels.div_ceil(1_000_000).max(1);
    u32::try_from(megapixels).map_err(|_| ThumbnailError::Unsupported)
}

fn render(source: &Path, size: u32) -> Result<Vec<u8>, ThumbnailError> {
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

    #[tokio::test]
    async fn pictures_wait_until_there_is_memory_for_them() {
        let folder = tempfile::tempdir().expect("a folder");
        let source = folder.path().join("small.png");
        image::RgbImage::new(4, 4).save(&source).expect("a picture");
        let thumbnails = Thumbnails::new(folder.path().join("made"));
        let all = thumbnails.memory.acquire_many(MEGAPIXELS_AT_ONCE).await;
        let cached = folder.path().join("made.webp");
        let short = std::time::Duration::from_millis(300);

        let early = tokio::time::timeout(short, thumbnails.draw(source.clone(), &cached, 2, None));
        assert!(early.await.is_err(), "drawn without any memory left");
        drop(all);

        assert!(thumbnails.draw(source, &cached, 2, None).await.is_ok());
    }

    #[tokio::test]
    async fn a_picture_that_waits_for_memory_holds_no_place() {
        let folder = tempfile::tempdir().expect("a folder");
        let source = folder.path().join("small.png");
        image::RgbImage::new(4, 4).save(&source).expect("a picture");
        let thumbnails = Thumbnails::new(folder.path().join("made"));
        let _all = thumbnails.memory.acquire_many(MEGAPIXELS_AT_ONCE).await;
        let cached = folder.path().join("made.webp");
        let places = thumbnails.permits.available_permits();
        let wait = std::time::Duration::from_millis(300);

        let drawing = tokio::time::timeout(wait, thumbnails.draw(source, &cached, 2, None));
        let looking = async {
            tokio::time::sleep(wait / 2).await;
            thumbnails.permits.available_permits()
        };
        let (drawn, free) = tokio::join!(drawing, looking);

        assert!(drawn.is_err());
        assert_eq!(free, places);
    }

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
}
