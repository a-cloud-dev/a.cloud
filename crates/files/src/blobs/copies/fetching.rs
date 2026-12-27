use std::collections::HashMap;
use std::fs::{File, OpenOptions};
use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use acloud_base::{Error, Result};
use futures_util::FutureExt;
use futures_util::future::{Shared, WeakShared};
use tokio::sync::Semaphore;

use super::{Copies, LocalCopy, PART, blocking, is_locked, lies_at};
use crate::blobs::{BoxFuture, Name, RemoteBlobs, Staged};
use crate::pipeline::write_into;

const LOOK_AGAIN: Duration = Duration::from_millis(50);
const FETCHES: usize = 4;

pub(super) type Fetch = BoxFuture<'static, std::result::Result<LocalCopy, Failure>>;

pub(super) type Running = Arc<Mutex<HashMap<String, WeakShared<Fetch>>>>;

pub(super) fn places() -> Arc<Semaphore> {
    Arc::new(Semaphore::new(FETCHES))
}

#[derive(Clone, Copy)]
pub(super) enum Failure {
    Missing,
    Broken,
}

impl From<Error> for Failure {
    fn from(error: Error) -> Self {
        if matches!(error, Error::NotFound) {
            return Self::Missing;
        }
        tracing::error!(%error, "a file could not be fetched from the blob store");
        Self::Broken
    }
}

impl From<Failure> for Error {
    fn from(failure: Failure) -> Self {
        match failure {
            Failure::Missing => Self::NotFound,
            Failure::Broken => Self::Storage { is_write: false },
        }
    }
}

impl Copies {
    pub(in crate::blobs) async fn fetched(
        &self,
        hash: &str,
        store: &Arc<dyn RemoteBlobs>,
    ) -> Result<LocalCopy> {
        if let Some(copy) = self.held(hash).await? {
            return Ok(copy);
        }
        Ok(self.fetch_of(hash, store).await?)
    }

    fn fetch_of(&self, hash: &str, store: &Arc<dyn RemoteBlobs>) -> Shared<Fetch> {
        let mut running = self.running.lock().unwrap_or_else(PoisonError::into_inner);
        running.retain(|_, fetch| fetch.upgrade().is_some());
        if let Some(fetch) = running.get(hash).and_then(WeakShared::upgrade) {
            return fetch;
        }
        let (copies, name, store) = (self.clone(), hash.to_owned(), Arc::clone(store));
        let fetch: Fetch = Box::pin(async move { Ok(copies.fetch(&name, store.as_ref()).await?) });
        let fetch = fetch.shared();
        running.extend(fetch.downgrade().map(|weak| (hash.to_owned(), weak)));
        fetch
    }

    async fn fetch(&self, hash: &str, store: &dyn RemoteBlobs) -> Result<LocalCopy> {
        let part = self.folder.join(hash).with_extension(PART);
        loop {
            let place = self.places.acquire().await;
            if let Some(copy) = self.held(hash).await? {
                return Ok(copy);
            }
            let Some(file) = claimed(&part)? else {
                drop(place);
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
            let (size, parts) = store.fetch(Name::Blob(hash)).await?;
            let (copies, own) = (self.clone(), file.try_clone()?);
            blocking(move || copies.reserve(&own, size)).await?;
            let limit = i64::try_from(size).ok();
            let (written, _) =
                write_into(file.try_clone()?, parts, limit, true, None::<()>).await?;
            if written.hash.as_deref() != Some(hash) || limit != Some(written.size) {
                return Err(Error::invalid(
                    "blob",
                    "the content is not what was asked for",
                ));
            }
            let copies = self.clone();
            return Ok(blocking(move || copies.keep(file, staged)).await?);
        }
    }
}

fn claimed(part: &Path) -> std::io::Result<Option<File>> {
    let file = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .open(part)?;
    Ok((is_locked(&file)? && lies_at(&file, part)?).then_some(file))
}
