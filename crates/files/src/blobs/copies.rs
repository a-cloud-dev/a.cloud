use std::fs::{File, OpenOptions, TryLockError};
use std::io::{ErrorKind, Result};
use std::ops::Deref;
use std::os::unix::fs::{FileExt, MetadataExt};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use tokio::task::spawn_blocking;

use super::{Remote, Staged};

const TOTAL: &str = ".total";
const PART: &str = "part";
const LOOK_AGAIN: Duration = Duration::from_millis(50);

#[derive(Clone, Debug)]
pub(super) struct Copies {
    folder: PathBuf,
    limit: u64,
}

#[derive(Debug)]
pub struct LocalCopy {
    path: PathBuf,
    held: Option<(File, Copies)>,
}

impl LocalCopy {
    pub(super) fn own(path: PathBuf) -> Self {
        Self { path, held: None }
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

impl Drop for LocalCopy {
    fn drop(&mut self) {
        let Some((file, copies)) = self.held.take() else {
            return;
        };
        let path = std::mem::take(&mut self.path);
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
        Ok(Self { folder, limit })
    }

    pub(super) async fn held(&self, hash: &str) -> Result<Option<LocalCopy>> {
        let (copies, path) = (self.clone(), self.folder.join(hash));
        spawn_blocking(move || copies.hold(path)).await?
    }

    pub(super) async fn fetched(
        &self,
        hash: &str,
        remote: &Remote,
    ) -> acloud_base::Result<LocalCopy> {
        let part = self.folder.join(hash).with_extension(PART);
        loop {
            if let Some(copy) = self.held(hash).await? {
                return Ok(copy);
            }
            let Some(file) = claimed(&part)? else {
                tokio::time::sleep(LOOK_AGAIN).await;
                continue;
            };
            let staged = Staged {
                path: part.clone(),
                is_kept: false,
            };
            if let Some(copy) = self.held(hash).await? {
                return Ok(copy);
            }
            remote.store.fetch(hash, &part).await?;
            let copies = self.clone();
            let kept = spawn_blocking(move || copies.keep(file, staged)).await;
            return Ok(kept.map_err(std::io::Error::other)??);
        }
    }

    pub(super) async fn remove(&self, hash: &str) -> Result<bool> {
        let (copies, path) = (self.clone(), self.folder.join(hash));
        spawn_blocking(move || {
            let _total = copies.total()?;
            is_removed(&path)
        })
        .await?
    }

    pub(super) async fn tidy(&self) -> Result<()> {
        let copies = self.clone();
        spawn_blocking(move || copies.make_room(&copies.total()?)).await?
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
                let held = Some((file, self.clone()));
                return Ok(Some(LocalCopy { path, held }));
            }
        }
    }

    fn keep(&self, file: File, mut staged: Staged) -> Result<LocalCopy> {
        let total = self.total()?;
        let path = staged.path.with_extension("");
        let size = file.metadata()?.len();
        let sum = read(&total)?.map(|sum| sum.saturating_add(self.counted(size)));
        if let Some(sum) = sum {
            write(&total, sum)?;
        }
        std::fs::rename(&staged.path, &path)?;
        staged.is_kept = true;
        file.lock_shared()?;
        file.set_modified(SystemTime::now())?;
        if sum.is_none_or(|sum| sum > self.limit) {
            self.make_room(&total)?;
        }
        let held = Some((file, self.clone()));
        Ok(LocalCopy { path, held })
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
        let is_part = |path: &Path| path.extension().is_some_and(|name| name == PART);
        let mut sum = copies
            .iter()
            .filter(|(_, _, path)| !is_part(path))
            .fold(0_u64, |sum, (_, size, _)| {
                sum.saturating_add(self.counted(*size))
            });
        let goal = if sum > self.limit {
            self.limit - self.limit / 10
        } else {
            self.limit
        };
        for (_, size, path) in &copies {
            if is_part(path) || *size > self.limit {
                is_removed(path)?;
            } else if sum > goal && is_removed(path)? {
                sum = sum.saturating_sub(*size);
            }
        }
        write(total, sum)
    }
}

fn claimed(part: &Path) -> Result<Option<File>> {
    let file = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .open(part)?;
    Ok((is_locked(&file)? && lies_at(&file, part)?).then_some(file))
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
