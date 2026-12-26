use std::cmp::Ordering;
use std::collections::HashMap;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, SystemTime};

use acloud_base::secret::random_token;
use acloud_base::{Db, Error, Result};
use bytes::Bytes;
use futures_util::Stream;
use tokio::fs;

use crate::blobs::{Blobs, Staged, StoredBlob, StreamError};
use crate::pipeline::write_file;

mod reservation;
mod whole;

use reservation::{Reservation, Sending};

const MAX_NAME_LENGTH: usize = 128;
const STALE_AFTER: Duration = Duration::from_secs(24 * 60 * 60);
const TEMP_PREFIX: &str = ".part-";
const MAX_OPEN_UPLOADS: usize = 64;
const MAX_CHUNKS: usize = 10_000;
const FRESH_FOLDER: Duration = Duration::from_secs(2);

type Sizes = HashMap<PathBuf, (SystemTime, i64)>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Chunk {
    pub name: String,
    pub size: i64,
}

#[derive(Clone, Debug)]
pub struct Uploads {
    db: Db,
    root: PathBuf,
    blobs: Blobs,
    sizes: Arc<Mutex<Sizes>>,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Space {
    pub limit: Option<i64>,
    pub declared: Option<i64>,
}

#[derive(Clone, Copy, Debug)]
pub struct Upload<'a> {
    pub person: i64,
    pub name: &'a str,
}

fn validate(field: &'static str, name: &str) -> Result<()> {
    let is_valid = (1..=MAX_NAME_LENGTH).contains(&name.len())
        && name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'-');
    if is_valid {
        Ok(())
    } else {
        Err(Error::invalid(
            field,
            "use 1 to 128 letters, digits, dashes or underscores",
        ))
    }
}

fn compare_chunks(left: &Chunk, right: &Chunk) -> Ordering {
    let key = |name: &str| {
        (
            name.trim_start_matches('0').len(),
            name.trim_start_matches('0').to_owned(),
        )
    };
    key(&left.name)
        .cmp(&key(&right.name))
        .then_with(|| left.name.cmp(&right.name))
}

fn sorted(mut chunks: Vec<Chunk>) -> Vec<Chunk> {
    let is_numeric = chunks
        .iter()
        .all(|chunk| chunk.name.bytes().all(|byte| byte.is_ascii_digit()));
    if is_numeric {
        chunks.sort_by(compare_chunks);
    } else {
        chunks.sort_by(|left, right| left.name.cmp(&right.name));
    }
    chunks
}

fn not_found(error: std::io::Error) -> Error {
    if error.kind() == ErrorKind::NotFound {
        Error::NotFound
    } else {
        Error::Io(error)
    }
}

fn if_present<T>(found: std::io::Result<T>) -> Result<Option<T>> {
    match found {
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        other => Ok(Some(other?)),
    }
}

impl Uploads {
    pub fn open(root: &Path, blobs: Blobs) -> Result<Self> {
        std::fs::create_dir_all(root)?;
        Ok(Self {
            db: blobs.db().clone(),
            root: root.to_owned(),
            blobs,
            sizes: Arc::default(),
        })
    }

    fn folder(&self, upload: Upload<'_>) -> Result<PathBuf> {
        validate("upload", upload.name)?;
        Ok(self.root.join(upload.person.to_string()).join(upload.name))
    }

    pub async fn begin(&self, upload: Upload<'_>) -> Result<()> {
        let folder = self.folder(upload)?;
        if let Some(parent) = folder.parent() {
            fs::create_dir_all(parent).await?;
            if count_dirs(parent).await? >= MAX_OPEN_UPLOADS {
                return Err(Error::QuotaExceeded);
            }
        }
        match fs::create_dir(&folder).await {
            Err(error) if error.kind() == ErrorKind::AlreadyExists => {
                Err(Error::AlreadyExists(upload.name.to_owned()))
            }
            other => Ok(other?),
        }
    }

    pub async fn put_chunk<S, E>(
        &self,
        upload: Upload<'_>,
        chunk: &str,
        body: S,
        space: Space,
    ) -> Result<()>
    where
        S: Stream<Item = std::result::Result<Bytes, E>> + Send,
        E: Into<StreamError>,
    {
        validate("chunk", chunk)?;
        let folder = self.folder(upload)?;
        let siblings = self.chunks(upload).await?;
        if siblings.len() >= MAX_CHUNKS && !siblings.iter().any(|existing| existing.name == chunk) {
            return Err(Error::QuotaExceeded);
        }
        let mut reservation = match space.limit {
            Some(limit) => {
                let piece = Sending::Piece {
                    of: upload,
                    name: chunk,
                };
                let open = Reservation::open(self, piece, limit, space.declared);
                Some(open.await?)
            }
            None => None,
        };
        let stored = receive(&folder, chunk, body, reservation.as_mut()).await;
        if stored.is_err()
            && let Some(reservation) = reservation
        {
            reservation.give_back().await;
        }
        stored
    }

    async fn stored_beside(&self, upload: Upload<'_>, chunk: &str) -> Result<i64> {
        let siblings = self.chunks(upload).await?;
        let own: i64 = siblings
            .iter()
            .filter(|existing| existing.name != chunk)
            .map(|existing| existing.size)
            .sum();
        Ok(own.saturating_add(self.open_bytes(upload.person, Some(upload.name)).await?))
    }

    async fn open_bytes(&self, person: i64, except: Option<&str>) -> Result<i64> {
        let folder = self.root.join(person.to_string());
        let Some(mut uploads) = if_present(fs::read_dir(&folder).await)? else {
            return Ok(0);
        };
        let mut total = 0_i64;
        while let Some(upload) = uploads.next_entry().await? {
            if except.is_some_and(|name| upload.file_name() == name) {
                continue;
            }
            total = total.saturating_add(self.folder_total(&upload.path()).await?);
        }
        Ok(total)
    }

    async fn folder_total(&self, folder: &Path) -> Result<i64> {
        let found = if_present(fs::metadata(folder).await)?;
        let Some(found) = found.filter(std::fs::Metadata::is_dir) else {
            return Ok(0);
        };
        let modified = found.modified()?;
        let is_settled = modified.elapsed().is_ok_and(|age| age > FRESH_FOLDER);
        let cached = self
            .sizes
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(folder)
            .copied();
        if let Some((_, total)) = cached.filter(|(at, _)| is_settled && *at == modified) {
            return Ok(total);
        }
        let mut total = 0_i64;
        let Some(mut entries) = if_present(fs::read_dir(folder).await)? else {
            return Ok(0);
        };
        while let Some(entry) = entries.next_entry().await? {
            total = total.saturating_add(chunk_of(&entry).await?.map_or(0, |chunk| chunk.size));
        }
        if is_settled {
            self.sizes
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .insert(folder.to_path_buf(), (modified, total));
        }
        Ok(total)
    }

    pub async fn chunks(&self, upload: Upload<'_>) -> Result<Vec<Chunk>> {
        let folder = self.folder(upload)?;
        let mut entries = fs::read_dir(&folder).await.map_err(not_found)?;
        let mut chunks = Vec::new();
        while let Some(entry) = entries.next_entry().await? {
            chunks.extend(chunk_of(&entry).await?);
        }
        Ok(sorted(chunks))
    }

    pub async fn assemble(
        &self,
        upload: Upload<'_>,
        size: Option<i64>,
        limit: Option<i64>,
    ) -> Result<StoredBlob> {
        let folder = self.folder(upload)?;
        let chunks = self.chunks(upload).await?;
        let total: i64 = chunks.iter().map(|chunk| chunk.size).sum();
        if size.is_some_and(|expected| expected != total) {
            return Err(Error::invalid(
                "size",
                "the chunks do not add up to the expected size",
            ));
        }
        let parts: Vec<PathBuf> = chunks
            .iter()
            .map(|chunk| folder.join(&chunk.name))
            .collect();
        self.blobs.adopt(&parts, limit).await
    }

    pub async fn delete_chunk(&self, upload: Upload<'_>, chunk: &str) -> Result<()> {
        validate("chunk", chunk)?;
        fs::remove_file(self.folder(upload)?.join(chunk))
            .await
            .map_err(not_found)
    }

    pub async fn abort(&self, upload: Upload<'_>) -> Result<()> {
        fs::remove_dir_all(self.folder(upload)?)
            .await
            .map_err(not_found)
    }

    pub async fn sweep(&self) -> Result<u64> {
        reservation::sweep(self).await?;
        let mut removed = 0;
        let mut users = fs::read_dir(&self.root).await?;
        while let Some(user) = users.next_entry().await? {
            if user.metadata().await?.is_dir() {
                removed += sweep_user(&user.path()).await?;
            }
        }
        Ok(removed)
    }
}

async fn chunk_of(entry: &fs::DirEntry) -> Result<Option<Chunk>> {
    let Ok(name) = entry.file_name().into_string() else {
        return Ok(None);
    };
    if validate("chunk", &name).is_err() {
        return Ok(None);
    }
    let found = if_present(entry.metadata().await)?.filter(std::fs::Metadata::is_file);
    Ok(found.map(|metadata| Chunk {
        name,
        size: i64::try_from(metadata.len()).unwrap_or(i64::MAX),
    }))
}

async fn receive<S, E>(
    folder: &Path,
    chunk: &str,
    body: S,
    reservation: Option<&mut Reservation<'_>>,
) -> Result<()>
where
    S: Stream<Item = std::result::Result<Bytes, E>> + Send,
    E: Into<StreamError>,
{
    if !fs::try_exists(folder).await.map_err(not_found)? {
        return Err(Error::NotFound);
    }
    let target = folder.join(chunk);
    let Some(reservation) = reservation else {
        let mut part = partial(folder, &random_token(16));
        write_file(part.path.clone(), body, None, false, None::<()>).await?;
        fs::rename(&part.path, target).await.map_err(not_found)?;
        part.is_kept = true;
        return Ok(());
    };
    let mut part = partial(folder, &reservation.id().to_string());
    let counted = reservation.counting(body);
    let written = write_file(part.path.clone(), counted, None, false, None::<()>).await;
    reservation.refused()?;
    written?;
    reservation.finish(&part.path, &target).await?;
    part.is_kept = true;
    Ok(())
}

fn partial(folder: &Path, name: &str) -> Staged {
    Staged {
        path: folder.join(format!("{TEMP_PREFIX}{name}")),
        is_kept: false,
    }
}

async fn discard(path: &Path) {
    if let Err(error) = fs::remove_file(path).await
        && error.kind() != ErrorKind::NotFound
    {
        tracing::warn!(%error, "could not remove a partial chunk");
    }
}

async fn sweep_user(user: &Path) -> Result<u64> {
    let mut removed = 0;
    let mut uploads = fs::read_dir(user).await?;
    while let Some(upload) = uploads.next_entry().await? {
        let metadata = upload.metadata().await?;
        let age = metadata.modified()?.elapsed().unwrap_or(Duration::ZERO);
        if metadata.is_dir() && age >= STALE_AFTER {
            fs::remove_dir_all(upload.path()).await?;
            removed += 1;
        }
    }
    let _ = fs::remove_dir(user).await;
    Ok(removed)
}

async fn count_dirs(folder: &Path) -> Result<usize> {
    let mut count = 0;
    let mut entries = fs::read_dir(folder).await?;
    while let Some(entry) = entries.next_entry().await? {
        count += usize::from(entry.metadata().await?.is_dir());
    }
    Ok(count)
}
