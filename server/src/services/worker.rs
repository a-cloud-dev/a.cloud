use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, SystemTime};

use tokio::sync::{Mutex as AsyncMutex, OwnedSemaphorePermit, Semaphore};

const PER_PERSON: usize = 2;
const CACHE_MAX_BYTES: u64 = 1024 * 1024 * 1024;
const CACHE_MAX_AGE: Duration = Duration::from_secs(30 * 24 * 3600);
const STALE_TEMPORARY: Duration = Duration::from_secs(3600);

#[derive(Debug)]
pub struct Busy;

pub struct Worker {
    cache: PathBuf,
    permits: Arc<Semaphore>,
    turns: Mutex<HashMap<String, Arc<AsyncMutex<()>>>>,
    people: Mutex<HashMap<i64, Arc<Semaphore>>>,
}

pub struct Slot {
    _person: OwnedSemaphorePermit,
    _all: OwnedSemaphorePermit,
}

pub struct Cached {
    path: PathBuf,
    key: String,
    size: u64,
    modified: SystemTime,
}

impl Worker {
    pub fn new(cache: PathBuf) -> Self {
        let workers = std::thread::available_parallelism()
            .map_or(2, usize::from)
            .max(2);
        Self::with_workers(cache, workers)
    }

    pub fn with_workers(cache: PathBuf, workers: usize) -> Self {
        Self {
            cache,
            permits: Arc::new(Semaphore::new(workers)),
            turns: Mutex::default(),
            people: Mutex::default(),
        }
    }

    pub async fn slot(&self, user_id: i64) -> Result<Slot, Busy> {
        let mine = {
            let mut people = self.people.lock().unwrap_or_else(PoisonError::into_inner);
            if people.len() > 1024 {
                people.retain(|_, permits| Arc::strong_count(permits) > 1);
            }
            Arc::clone(
                people
                    .entry(user_id)
                    .or_insert_with(|| Arc::new(Semaphore::new(PER_PERSON))),
            )
        };
        let person = mine.try_acquire_owned().map_err(|_| Busy)?;
        let all = Arc::clone(&self.permits)
            .acquire_owned()
            .await
            .map_err(|_| Busy)?;
        Ok(Slot {
            _person: person,
            _all: all,
        })
    }

    pub fn path(&self, key: &str, suffix: &str) -> PathBuf {
        let shard = key.get(..2).unwrap_or("00");
        self.cache.join(shard).join(format!("{key}.{suffix}"))
    }

    pub fn turn(&self, key: &str) -> Arc<AsyncMutex<()>> {
        let mut turns = self.turns.lock().unwrap_or_else(PoisonError::into_inner);
        if turns.len() > 1024 {
            turns.retain(|_, turn| Arc::strong_count(turn) > 1);
        }
        Arc::clone(turns.entry(key.to_owned()).or_default())
    }

    pub async fn read(&self, key: &str, suffix: &str) -> Option<Vec<u8>> {
        tokio::fs::read(self.path(key, suffix)).await.ok()
    }

    pub async fn write(&self, key: &str, suffix: &str, bytes: &[u8]) -> std::io::Result<()> {
        write_atomic(&self.path(key, suffix), bytes).await
    }

    pub async fn sweep(&self, keeps: impl Fn(&str) -> bool) -> u64 {
        let mut removed = 0;
        let mut kept: Vec<Cached> = Vec::new();
        for entry in self.cached().await {
            let is_orphan = !keeps(&entry.key);
            let is_old = entry.modified.elapsed().unwrap_or_default() > CACHE_MAX_AGE;
            let is_stale = entry
                .path
                .extension()
                .is_some_and(|e| e.to_string_lossy().starts_with("tmp"))
                && entry.modified.elapsed().unwrap_or_default() > STALE_TEMPORARY;
            if is_orphan || is_old || is_stale {
                removed += u64::from(tokio::fs::remove_file(&entry.path).await.is_ok());
            } else {
                kept.push(entry);
            }
        }
        removed + Self::trim(kept, CACHE_MAX_BYTES).await
    }

    pub async fn trim(mut kept: Vec<Cached>, cap: u64) -> u64 {
        let mut total: u64 = kept.iter().map(|entry| entry.size).sum();
        kept.sort_by_key(|entry| entry.modified);
        let mut removed = 0;
        for entry in kept {
            if total <= cap {
                break;
            }
            if tokio::fs::remove_file(&entry.path).await.is_ok() {
                total = total.saturating_sub(entry.size);
                removed += 1;
            }
        }
        removed
    }

    pub async fn cached(&self) -> Vec<Cached> {
        let mut found = Vec::new();
        let Ok(mut shards) = tokio::fs::read_dir(&self.cache).await else {
            return found;
        };
        while let Ok(Some(shard)) = shards.next_entry().await {
            let Ok(mut files) = tokio::fs::read_dir(shard.path()).await else {
                continue;
            };
            while let Ok(Some(file)) = files.next_entry().await {
                let Ok(meta) = file.metadata().await else {
                    continue;
                };
                let name = file.file_name().to_string_lossy().into_owned();
                let key = name.split('.').next().unwrap_or_default().to_owned();
                found.push(Cached {
                    path: file.path(),
                    key,
                    size: meta.len(),
                    modified: meta.modified().unwrap_or(SystemTime::UNIX_EPOCH),
                });
            }
        }
        found
    }
}

pub async fn write_atomic(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        tokio::fs::create_dir_all(parent).await?;
    }
    let scratch = path.with_extension(format!("tmp{}", laravel::str::random(8)));
    tokio::fs::write(&scratch, bytes).await?;
    tokio::fs::rename(&scratch, path).await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch() -> PathBuf {
        let path = std::env::temp_dir().join(format!("acloud-worker-{}", laravel::str::random(10)));
        std::fs::create_dir_all(&path).expect("scratch");
        path
    }

    fn put(cache: &Path, key: &str, suffix: &str, bytes: usize) -> PathBuf {
        let shard = cache.join(key.get(..2).unwrap_or("00"));
        std::fs::create_dir_all(&shard).expect("shard");
        let path = shard.join(format!("{key}.{suffix}"));
        std::fs::write(&path, vec![b'x'; bytes]).expect("write");
        path
    }

    fn age(path: &Path, seconds: u64) {
        let file = std::fs::File::options()
            .write(true)
            .open(path)
            .expect("open");
        file.set_modified(SystemTime::now() - Duration::from_secs(seconds))
            .expect("age");
    }

    #[tokio::test]
    async fn the_sweep_removes_what_nothing_keeps_what_is_old_and_what_is_over_the_cap() {
        let root = scratch();
        let worker = Worker::new(root.join("cache"));
        let live = "a".repeat(64);
        let kept = put(&worker.cache, &live, "meta", 10);
        let kept_model = put(&worker.cache, &live, "model.gz", 10);
        let gone = put(&worker.cache, &"f".repeat(64), "model.gz", 10);
        let blank = put(&worker.cache, "blank-document", "meta", 10);
        let keeps = |key: &str| key == live || key.starts_with("blank");

        assert_eq!(worker.sweep(keeps).await, 1);
        assert!(kept.exists() && kept_model.exists() && blank.exists() && !gone.exists());

        age(&kept_model, 31 * 24 * 3600);
        assert_eq!(worker.sweep(keeps).await, 1, "old entries go");
        assert!(!kept_model.exists() && kept.exists());
        std::fs::remove_dir_all(&root).expect("clean");
    }

    #[tokio::test]
    async fn the_cache_is_trimmed_oldest_first_to_its_size_cap() {
        let root = scratch();
        let worker = Worker::new(root.join("cache"));
        let oldest = put(&worker.cache, &"a".repeat(64), "model.gz", 600);
        let middle = put(&worker.cache, &"b".repeat(64), "model.gz", 600);
        let newest = put(&worker.cache, &"c".repeat(64), "model.gz", 600);
        age(&oldest, 300);
        age(&middle, 200);
        age(&newest, 100);
        let entries = worker.cached().await;
        assert_eq!(Worker::trim(entries, 1300).await, 1);
        assert!(!oldest.exists() && middle.exists() && newest.exists());
        std::fs::remove_dir_all(&root).expect("clean");
    }

    #[tokio::test]
    async fn work_is_limited_per_person_and_does_not_block_other_people() {
        let worker = Worker::with_workers(scratch().join("cache"), 8);
        let first = worker.slot(1).await.expect("first");
        let second = worker.slot(1).await.expect("second");
        assert!(worker.slot(1).await.is_err());
        let other = worker.slot(2).await.expect("another person is not held up");
        drop((first, second, other));
        assert!(
            worker.slot(1).await.is_ok(),
            "finished work frees the place"
        );
    }
}
