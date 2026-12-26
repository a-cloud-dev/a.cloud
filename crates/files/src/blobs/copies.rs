use std::fs::{File, OpenOptions, TryLockError};
use std::io::{ErrorKind, Result};
use std::ops::Deref;
use std::os::unix::fs::{FileExt, MetadataExt};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;

use acloud_base::secret::random_token;
use tokio::sync::Semaphore;
use tokio::task::spawn_blocking;

use super::Staged;

mod fetching;

use fetching::Running;

const TOTAL: &str = ".total";
const PART: &str = "part";

#[derive(Clone, Debug)]
pub(super) struct Copies {
    folder: PathBuf,
    limit: u64,
    places: Arc<Semaphore>,
    running: Running,
}

#[derive(Clone, Debug)]
pub struct LocalCopy {
    path: PathBuf,
    _held: Option<Arc<Held>>,
}

#[derive(Debug)]
struct Held {
    path: PathBuf,
    file: Option<File>,
    copies: Copies,
}

impl LocalCopy {
    pub(super) fn own(path: PathBuf) -> Self {
        Self { path, _held: None }
    }
}

impl Deref for LocalCopy {
    type Target = Path;

    fn deref(&self) -> &Path {
        &self.path
    }
}

impl AsRef<Path> for LocalCopy {
    fn as_ref(&self) -> &Path {
        &self.path
    }
}

impl Drop for Held {
    fn drop(&mut self) {
        let Some(file) = self.file.take() else {
            return;
        };
        let (path, copies) = (std::mem::take(&mut self.path), self.copies.clone());
        let release = move || {
            if let Err(error) = copies.release(file, &path) {
                tracing::warn!(path = %path.display(), %error, "a copy could not make room");
            }
        };
        match tokio::runtime::Handle::try_current() {
            Ok(runtime) => drop(runtime.spawn_blocking(release)),
            Err(_) => release(),
        }
    }
}

impl Copies {
    pub(super) fn open(folder: PathBuf, limit: u64) -> Result<Self> {
        std::fs::create_dir_all(&folder)?;
        if !has_locks(&folder)? {
            tracing::error!(
                folder = %folder.display(),
                "file locks (flock) do not work in this folder, so copies of files from S3 can \
                 vanish while they are read; put DATA_DIR on a disk where flock works"
            );
        }
        Ok(Self {
            folder,
            limit,
            places: fetching::places(),
            running: Arc::default(),
        })
    }

    pub(super) async fn held(&self, hash: &str) -> Result<Option<LocalCopy>> {
        let (copies, path) = (self.clone(), self.folder.join(hash));
        blocking(move || copies.hold(path)).await
    }

    pub(super) async fn remove(&self, hash: &str) -> Result<bool> {
        let (copies, path) = (self.clone(), self.folder.join(hash));
        blocking(move || {
            let _total = copies.total()?;
            is_removed(&path)
        })
        .await
    }

    pub(super) async fn tidy(&self) -> Result<()> {
        let copies = self.clone();
        blocking(move || copies.make_room(&copies.total()?)).await
    }

    fn hold(&self, path: PathBuf) -> Result<Option<LocalCopy>> {
        loop {
            let file = match File::open(&path) {
                Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
                opened => opened?,
            };
            file.lock_shared()?;
            if lies_at(&file, &path)? {
                file.set_modified(SystemTime::now())?;
                return Ok(Some(self.copy(path, file)));
            }
        }
    }

    fn copy(&self, path: PathBuf, file: File) -> LocalCopy {
        let held = Held {
            path: path.clone(),
            file: Some(file),
            copies: self.clone(),
        };
        LocalCopy {
            path,
            _held: Some(Arc::new(held)),
        }
    }

    fn reserve(&self, part: &File, size: u64) -> Result<()> {
        let total = self.total()?;
        part.set_len(size)?;
        let sum = read(&total)?.map(|sum| sum.saturating_add(self.counted(size)));
        match sum.filter(|sum| *sum <= self.limit) {
            Some(sum) => write(&total, sum),
            None => self.make_room(&total),
        }
    }

    fn keep(&self, file: File, mut staged: Staged) -> Result<LocalCopy> {
        let _total = self.total()?;
        let path = staged.path.with_extension("");
        std::fs::rename(&staged.path, &path)?;
        staged.is_kept = true;
        file.lock_shared()?;
        file.set_modified(SystemTime::now())?;
        Ok(self.copy(path, file))
    }

    fn release(&self, file: File, path: &Path) -> Result<()> {
        let size = file.metadata()?.len();
        drop(file);
        let total = self.total()?;
        if size > self.limit {
            is_removed(path)?;
        }
        if read(&total)?.is_none_or(|sum| sum > self.limit) {
            self.make_room(&total)?;
        }
        Ok(())
    }

    fn total(&self) -> Result<File> {
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(self.folder.join(TOTAL))?;
        file.lock()?;
        Ok(file)
    }

    fn counted(&self, size: u64) -> u64 {
        if size > self.limit { 0 } else { size }
    }

    fn make_room(&self, total: &File) -> Result<()> {
        let mut copies = Vec::new();
        for entry in std::fs::read_dir(&self.folder)? {
            let path = entry?.path();
            if path.ends_with(TOTAL) {
                continue;
            }
            match std::fs::metadata(&path) {
                Err(error) if error.kind() == ErrorKind::NotFound => {}
                found => {
                    let found = found?;
                    copies.push((found.modified()?, found.len(), path));
                }
            }
        }
        copies.sort_unstable();
        let mut sum = 0_u64;
        for (_, size, path) in &copies {
            let is_part = path.extension().is_some_and(|name| name == PART);
            if !is_part || !is_removed(path)? {
                sum = sum.saturating_add(self.counted(*size));
            }
        }
        let goal = if sum > self.limit {
            self.limit - self.limit / 10
        } else {
            self.limit
        };
        for (_, size, path) in &copies {
            if *size > self.limit {
                is_removed(path)?;
            } else if sum > goal && is_removed(path)? {
                sum = sum.saturating_sub(*size);
            }
        }
        write(total, sum)
    }
}

async fn blocking<T: Send + 'static>(
    act: impl FnOnce() -> Result<T> + Send + 'static,
) -> Result<T> {
    spawn_blocking(act).await?
}

fn has_locks(folder: &Path) -> Result<bool> {
    let probe = Staged {
        path: folder.join(random_token(24)).with_extension(PART),
        is_kept: false,
    };
    let first = File::create(&probe.path)?;
    Ok(excludes(&first, &File::open(&probe.path)?))
}

fn excludes(first: &File, second: &File) -> bool {
    first.try_lock().is_ok() && matches!(second.try_lock(), Err(TryLockError::WouldBlock))
}

fn is_removed(path: &Path) -> Result<bool> {
    let file = match File::open(path) {
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(true),
        opened => opened?,
    };
    let is_free = is_locked(&file)? && lies_at(&file, path)?;
    if is_free {
        std::fs::remove_file(path)?;
    }
    Ok(is_free)
}

fn is_locked(file: &File) -> Result<bool> {
    match file.try_lock() {
        Ok(()) => Ok(true),
        Err(TryLockError::WouldBlock) => Ok(false),
        Err(TryLockError::Error(error)) => Err(error),
    }
}

fn lies_at(file: &File, path: &Path) -> Result<bool> {
    let held = file.metadata()?;
    match std::fs::metadata(path) {
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(false),
        found => {
            let found = found?;
            Ok((found.dev(), found.ino()) == (held.dev(), held.ino()))
        }
    }
}

fn read(total: &File) -> Result<Option<u64>> {
    let mut bytes = [0_u8; 8];
    match total.read_exact_at(&mut bytes, 0) {
        Err(error) if error.kind() == ErrorKind::UnexpectedEof => Ok(None),
        read => read.map(|()| Some(u64::from_le_bytes(bytes))),
    }
}

fn write(total: &File, sum: u64) -> Result<()> {
    total.write_all_at(&sum.to_le_bytes(), 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn locks_that_keep_nobody_out_are_noticed() -> Result<()> {
        let folder = tempfile::tempdir()?;
        assert!(has_locks(folder.path())?);
        let file = File::create(folder.path().join("a"))?;
        assert!(!excludes(&file, &file.try_clone()?));
        assert_eq!(std::fs::read_dir(folder.path())?.count(), 1);
        Ok(())
    }
}
