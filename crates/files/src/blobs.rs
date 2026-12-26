use std::fmt::Debug;
use std::future::Future;
use std::io::ErrorKind;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::sync::Arc;
use std::time::Duration;

use acloud_base::secret::{random_token, unix_now};
use acloud_base::{Db, Error, Result};
use bytes::Bytes;
use futures_util::{Stream, StreamExt, TryStreamExt};
use sqlx::PgConnection;
use tokio::fs::{self, File};
use tokio::sync::Semaphore;

use crate::pipeline::{read_range, write_file};

mod arriving;
mod copies;
pub(crate) mod pieces;
mod reading_on;
mod sweep;

use arriving::Place;
use copies::Copies;
pub use copies::LocalCopy;
use pieces::{forget_older_uploads, loosen};

pub const PART_BYTES: u64 = 64 * 1024 * 1024;
pub const PARTS_AT_ONCE: u32 = 16;
const HASH_LENGTH: usize = 64;
const CLAIM_EVERY: Duration = Duration::from_secs(10 * 60);
const HOLD: &str = "SELECT count(pg_advisory_xact_lock(1, hashtext(blob))::text)
    FROM (SELECT blob FROM unnest($1::text[]) AS held (blob) ORDER BY hashtext(blob)) AS sorted";
const RELEASE: &str = "INSERT INTO dead_blobs (blob, dead_since)
    SELECT DISTINCT blob, $2 FROM unnest($1::text[]) AS released (blob) ORDER BY blob
    ON CONFLICT (blob) DO UPDATE SET dead_since = excluded.dead_since";

pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;
pub type BlobStream = Pin<Box<dyn Stream<Item = std::io::Result<Bytes>> + Send>>;
pub type StreamError = Box<dyn std::error::Error + Send + Sync>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoredBlob {
    pub hash: String,
    pub size: i64,
}

pub trait Tap: Send + 'static {
    fn update(&mut self, bytes: &[u8]);
}

impl Tap for () {
    fn update(&mut self, _: &[u8]) {}
}

impl<T: Tap> Tap for Option<T> {
    fn update(&mut self, bytes: &[u8]) {
        if let Some(tap) = self {
            tap.update(bytes);
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Backend {
    Local,
    S3,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Name<'a> {
    Blob(&'a str),
    Piece(&'a str),
}

pub trait RemoteBlobs: Send + Sync + Debug {
    fn backend(&self) -> Backend;
    fn put<'a>(&'a self, name: Name<'a>, file: &'a Path) -> BoxFuture<'a, Result<()>>;
    fn begin<'a>(&'a self, name: Name<'a>) -> BoxFuture<'a, Result<Box<dyn Parts>>>;
    fn copy<'a>(&'a self, from: Name<'a>, to: Name<'a>, size: u64) -> BoxFuture<'a, Result<()>>;
    fn read<'a>(&'a self, name: Name<'a>, range: Range<u64>) -> BoxFuture<'a, Result<BlobStream>>;
    fn fetch<'a>(&'a self, name: Name<'a>) -> BoxFuture<'a, Result<(u64, BlobStream)>>;
    fn delete<'a>(&'a self, name: Name<'a>) -> BoxFuture<'a, Result<()>>;
    fn abandon<'a>(&'a self, name: Name<'a>) -> BoxFuture<'a, Result<()>> {
        self.delete(name)
    }
    fn abort_leftovers(&self, older_than: Duration) -> BoxFuture<'_, Result<u64>>;
}

pub trait Parts: Send {
    fn send<'a>(&'a mut self, file: &'a Path) -> BoxFuture<'a, Result<()>>;
    fn finish(&mut self) -> BoxFuture<'_, Result<()>>;
}

#[derive(Clone, Debug)]
pub struct Remote {
    pub store: Arc<dyn RemoteBlobs>,
    pub copy_bytes: u64,
    pub part_bytes: u64,
    pub parts_at_once: u32,
}

pub async fn hold(c: &mut PgConnection, hashes: &[&str]) -> Result<()> {
    sqlx::query(HOLD).bind(hashes).execute(c).await?;
    Ok(())
}

pub async fn release(c: &mut PgConnection, hashes: &[&str]) -> Result<()> {
    sqlx::query(RELEASE)
        .bind(hashes)
        .bind(unix_now())
        .execute(c)
        .await?;
    Ok(())
}

#[derive(Clone, Debug)]
pub struct Blobs {
    db: Db,
    root: PathBuf,
    remote: Option<(Remote, Copies)>,
    claim_every: Duration,
    laid: Arc<Semaphore>,
}

pub(crate) struct Staged {
    pub(crate) path: PathBuf,
    pub(crate) is_kept: bool,
}

impl Drop for Staged {
    fn drop(&mut self) {
        if !self.is_kept
            && let Err(error) = std::fs::remove_file(&self.path)
            && error.kind() != ErrorKind::NotFound
        {
            tracing::warn!(path = %self.path.display(), %error, "could not remove a staged upload");
        }
    }
}

impl Blobs {
    pub fn open(db: Db, root: &Path, remote: Option<Remote>) -> Result<Self> {
        forget_older_uploads(root);
        std::fs::create_dir_all(root.join("blobs"))?;
        std::fs::create_dir_all(root.join("staging"))?;
        std::fs::create_dir_all(root.join("pieces"))?;
        let at_once = remote
            .as_ref()
            .map_or(1, |remote| remote.parts_at_once.max(1));
        let remote = remote
            .map(|remote| {
                let remote = Remote {
                    parts_at_once: at_once,
                    ..remote
                };
                let copies = Copies::open(root.join("copies"), remote.copy_bytes)?;
                Ok::<_, Error>((remote, copies))
            })
            .transpose()?;
        Ok(Self {
            db,
            root: root.to_owned(),
            remote,
            claim_every: CLAIM_EVERY,
            laid: Arc::new(Semaphore::new(at_once as usize)),
        })
    }

    pub fn claiming_every(self, claim_every: Duration) -> Self {
        Self {
            claim_every,
            ..self
        }
    }

    pub fn backend(&self) -> Backend {
        self.remote
            .as_ref()
            .map_or(Backend::Local, |(remote, _)| remote.store.backend())
    }

    pub async fn store<S, E, T>(
        &self,
        body: S,
        limit: Option<i64>,
        tap: T,
    ) -> Result<(StoredBlob, T)>
    where
        S: Stream<Item = std::result::Result<Bytes, E>> + Send,
        E: Into<StreamError>,
        T: Tap,
    {
        if let Some((remote, _)) = &self.remote {
            return self.store_remotely(remote, body, limit, tap).await;
        }
        let mut staged = self.stage();
        let (written, tap) = write_file(staged.path.clone(), body, limit, true, Some(tap)).await?;
        let (Some(hash), Some(tap)) = (written.hash, tap) else {
            return Err(Error::WorkerStopped);
        };
        self.keep(&mut staged, &hash).await?;
        let size = written.size;

        Ok((StoredBlob { hash, size }, tap))
    }

    async fn store_remotely<S, E, T>(
        &self,
        remote: &Remote,
        body: S,
        limit: Option<i64>,
        tap: T,
    ) -> Result<(StoredBlob, T)>
    where
        S: Stream<Item = std::result::Result<Bytes, E>> + Send,
        E: Into<StreamError>,
        T: Tap,
    {
        let piece = random_token(24);
        let source = Name::Piece(&piece);
        let arriving = self.arrive((remote, &piece), body, limit, tap);
        let arrived = self.while_claimed(source, arriving).await?;
        let (hash, size) = (arrived.hash, arrived.size);
        let target = Name::Blob(&hash);
        self.claim(target).await?;
        let moving = match &arrived.place {
            Place::File(laid) => remote.store.put(target, laid.path()),
            Place::Piece => remote.store.copy(source, target, size.unsigned_abs()),
        };
        self.while_claimed(target, moving).await?;
        self.claim(target).await?;
        if matches!(arrived.place, Place::Piece) {
            self.discard(&[piece]).await;
        }
        Ok((StoredBlob { hash, size }, arrived.tap))
    }

    pub async fn adopt(&self, files: &[PathBuf], limit: Option<i64>) -> Result<StoredBlob> {
        let content: BlobStream = futures_util::stream::iter(files.to_vec())
            .then(|file| async move { opened(&file).await })
            .try_flatten()
            .boxed();
        let (stored, ()) = self.store(content, limit, ()).await?;
        Ok(stored)
    }

    pub async fn read(&self, hash: &str, range: Range<u64>) -> Result<BlobStream> {
        match File::open(self.path(hash)?).await {
            Err(error) if error.kind() == ErrorKind::NotFound => {}
            opened => return Ok(read_range(opened?.into_std().await, range)),
        }
        let (remote, copies) = self.remote.as_ref().ok_or(Error::NotFound)?;
        if range.is_empty() {
            return Ok(Box::pin(futures_util::stream::empty()));
        }
        let Some(copy) = copies.held(hash).await? else {
            return remote.store.read(Name::Blob(hash), range).await;
        };
        let parts = read_range(File::open(&copy).await?.into_std().await, range);
        Ok(Box::pin(parts.inspect(move |_| {
            let _in_use = &copy;
        })))
    }

    pub async fn start(&self, hash: &str, most: u64) -> Result<Vec<u8>> {
        let parts: Vec<Bytes> = self.read(hash, 0..most).await?.try_collect().await?;
        Ok(parts.concat())
    }

    pub async fn local(&self, hash: &str) -> Result<LocalCopy> {
        let own = self.path(hash)?;
        if fs::try_exists(&own).await? {
            return Ok(LocalCopy::own(own));
        }
        let (remote, copies) = self.remote.as_ref().ok_or(Error::NotFound)?;
        copies.fetched(hash, &remote.store).await
    }

    pub async fn copy_to(&self, hash: &str, to: &Path) -> Result<u64> {
        if let Some(parent) = to.parent() {
            fs::create_dir_all(parent).await?;
        }
        let mut staged = Staged {
            path: to.with_extension("partial"),
            is_kept: false,
        };
        let content = self.whole(hash).await?;
        let (written, _) = write_file(staged.path.clone(), content, None, true, None::<()>).await?;
        if written.hash.as_deref() != Some(hash) {
            return Err(Error::invalid("blob", format!("{hash} is corrupt")));
        }
        fs::rename(&staged.path, to).await?;
        staged.is_kept = true;
        Ok(written.size.unsigned_abs())
    }

    async fn whole(&self, hash: &str) -> Result<BlobStream> {
        match opened(&self.path(hash)?).await {
            Err(error) if error.kind() == ErrorKind::NotFound => {}
            content => return Ok(content?),
        }
        let (remote, _) = self.remote.as_ref().ok_or(Error::NotFound)?;
        Ok(remote.store.fetch(Name::Blob(hash)).await?.1)
    }

    pub fn staging_directory(&self) -> PathBuf {
        self.root.join("staging")
    }

    fn path(&self, hash: &str) -> Result<PathBuf> {
        if hash.len() != HASH_LENGTH || !hash.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return Err(Error::invalid("blob", "not a content hash"));
        }
        Ok(self
            .root
            .join("blobs")
            .join(&hash[..2])
            .join(&hash[2..4])
            .join(hash))
    }

    fn stage(&self) -> Staged {
        Staged {
            path: self.staging_directory().join(random_token(24)),
            is_kept: false,
        }
    }

    async fn keep(&self, staged: &mut Staged, hash: &str) -> Result<()> {
        let target = self.path(hash)?;
        let mut tx = self.db.begin();
        let connection = tx.conn().await?;
        hold(connection, &[hash]).await?;
        release(connection, &[hash]).await?;
        place(&staged.path, &target).await?;
        staged.is_kept = true;
        tx.commit().await
    }

    async fn while_claimed<T>(
        &self,
        name: Name<'_>,
        work: impl Future<Output = Result<T>>,
    ) -> Result<T> {
        tokio::select! {
            done = work => done,
            never = self.stay_claimed(name) => never,
        }
    }

    async fn stay_claimed(&self, name: Name<'_>) -> ! {
        loop {
            tokio::time::sleep(self.claim_every).await;
            if let Err(error) = self.claim(name).await {
                tracing::warn!(%error, "a long upload could not be claimed again");
            }
        }
    }

    async fn claim(&self, name: Name<'_>) -> Result<()> {
        let mut tx = self.db.begin();
        let connection = tx.conn().await?;
        match name {
            Name::Blob(hash) => {
                hold(connection, &[hash]).await?;
                release(connection, &[hash]).await?;
            }
            Name::Piece(piece) => loosen(connection, &[piece.to_owned()]).await?,
        }
        tx.commit().await
    }
}

async fn opened(file: &Path) -> std::io::Result<BlobStream> {
    let file = File::open(file).await?;
    let size = file.metadata().await?.len();
    Ok(read_range(file.into_std().await, 0..size))
}

fn gone(removed: std::io::Result<()>) -> Result<()> {
    match removed {
        Err(error) if error.kind() != ErrorKind::NotFound => Err(error.into()),
        _ => Ok(()),
    }
}

async fn place(from: &Path, to: &Path) -> Result<()> {
    if let Some(parent) = to.parent() {
        fs::create_dir_all(parent).await?;
    }
    Ok(fs::rename(from, to).await?)
}
