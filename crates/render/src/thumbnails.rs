use std::collections::HashMap;
use std::hash::Hash;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError, Weak};

use crate::{Kind, MAX_SOURCE_BYTES, RenderError, available, render_in_child};
use tokio::sync::{OwnedSemaphorePermit, Semaphore};

const PER_VISITOR: usize = 2;
const ORIGINALS_AT_ONCE: usize = 2;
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
    originals: Arc<Semaphore>,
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
            originals: Arc::new(Semaphore::new(ORIGINALS_AT_ONCE)),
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
        let kind = Kind::of_mime(wanted.mime).unwrap_or(Kind::Original);
        Ok(self.draw(source, &cached, wanted.size, kind).await?)
    }

    pub async fn drawn_before(&self, content: &str, size: u32) -> Option<Vec<u8>> {
        let cached = self.path_for(content, size);
        read_if_present(&cached).await.ok().flatten()
    }

    async fn memory(&self) -> Result<OwnedSemaphorePermit, ThumbnailError> {
        Arc::clone(&self.originals)
            .acquire_owned()
            .await
            .map_err(|_| ThumbnailError::WorkerStopped)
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
        kind: Kind,
    ) -> Result<Vec<u8>, ThumbnailError> {
        let _memory = match kind {
            Kind::Original => Some(self.memory().await?),
            _ => None,
        };
        let _permit = Arc::clone(&self.permits)
            .acquire_owned()
            .await
            .map_err(|_| ThumbnailError::WorkerStopped)?;
        let bytes = render_in_child(kind, source.as_ref(), size).await?;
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

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn pictures_wait_until_there_is_memory_for_them() {
        let folder = tempfile::tempdir().expect("a folder");
        let source = folder.path().join("small.png");
        image::RgbImage::new(4, 4).save(&source).expect("a picture");
        let thumbnails = Thumbnails::new(folder.path().join("made"));
        let all = thumbnails.originals.acquire_many(2).await;
        let cached = folder.path().join("made.webp");
        let short = std::time::Duration::from_millis(300);

        let draw = || thumbnails.draw(source.clone(), &cached, 2, Kind::Original);
        let early = tokio::time::timeout(short, draw());
        assert!(early.await.is_err(), "drawn without any memory left");
        drop(all);

        let later = tokio::time::timeout(std::time::Duration::from_secs(30), draw());
        assert!(later.await.is_ok(), "still waits although there is memory");
    }

    #[tokio::test]
    async fn a_picture_that_waits_for_memory_holds_no_place() {
        let folder = tempfile::tempdir().expect("a folder");
        let source = folder.path().join("small.png");
        image::RgbImage::new(4, 4).save(&source).expect("a picture");
        let thumbnails = Thumbnails::new(folder.path().join("made"));
        let _all = thumbnails.originals.acquire_many(2).await;
        let cached = folder.path().join("made.webp");
        let places = thumbnails.permits.available_permits();
        let wait = std::time::Duration::from_millis(300);

        let drawing =
            tokio::time::timeout(wait, thumbnails.draw(source, &cached, 2, Kind::Original));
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
}
