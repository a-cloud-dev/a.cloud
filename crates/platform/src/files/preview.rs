use std::collections::HashMap;
use std::future::Future;
use std::path::Path;
use std::pin::Pin;
use std::sync::{Arc, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use tokio::sync::{Mutex, OwnedMutexGuard, OwnedSemaphorePermit, Semaphore};

use acloud_files::previews::{Previews, keep};

use crate::files::access::Access;
use crate::files::kinds::person_of;
use crate::files::{Drive, node_of, refused};
use crate::{CallBlobs, Uploader};
use acloud_files::Permissions;
use acloud_rights::{
    Call as Invocation, Error as CapabilityError, Principal, Result as CapabilityResult,
};

const MAX_PICTURE: i64 = 1 << 20;
const MAX_DRAWN_FROM: i64 = 50 << 20;

const FAILURE_KEPT: Duration = Duration::from_secs(3600);

type App = (String, String);

#[derive(Default)]
struct Waiting {
    people: HashMap<(App, i64), Arc<Mutex<()>>>,
    apps: HashMap<App, Arc<Semaphore>>,
    failed: HashMap<String, Instant>,
}

#[derive(Clone, Default)]
pub(super) struct Turns(Arc<std::sync::Mutex<Waiting>>);

impl Turns {
    fn waiting(&self) -> MutexGuard<'_, Waiting> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    async fn of(
        &self,
        by: &Invocation,
        person: i64,
        places: usize,
    ) -> CapabilityResult<(OwnedMutexGuard<()>, OwnedSemaphorePermit)> {
        let app = (by.tenant.clone(), by.plugin.clone());
        let (turn, share) = {
            let mut waiting = self.waiting();
            let turn = waiting.people.entry((app.clone(), person)).or_default();
            let turn = turn.clone();
            let fresh = || Arc::new(Semaphore::new((places / 2).max(1)));
            (turn, waiting.apps.entry(app).or_insert_with(fresh).clone())
        };
        let turn = turn.lock_owned().await;
        let place = share.acquire_owned().await;
        let place =
            place.map_err(|_| CapabilityError::Invalid("no picture a.cloud can draw".into()))?;
        Ok((turn, place))
    }

    fn has_failed(&self, content: &str) -> bool {
        let failed = self.waiting().failed.get(content).copied();
        failed.is_some_and(|when| when.elapsed() < FAILURE_KEPT)
    }

    fn failed(&self, content: &str) {
        let mut waiting = self.waiting();
        waiting
            .failed
            .retain(|_, when| when.elapsed() < FAILURE_KEPT);
        waiting.failed.insert(content.to_owned(), Instant::now());
    }
}

pub trait PreviewPainter: Send + Sync {
    fn draws(&self, mime: &str, size: i64) -> bool {
        mime.starts_with("image/") && size <= MAX_DRAWN_FROM
    }

    fn places(&self) -> usize {
        2
    }

    fn kept<'a>(
        &'a self,
        _content: &'a str,
    ) -> Pin<Box<dyn Future<Output = Option<Vec<u8>>> + Send + 'a>> {
        Box::pin(async { None })
    }

    fn small<'a>(
        &'a self,
        picture: &'a Path,
        content: &'a str,
        mime: &'a str,
    ) -> Pin<Box<dyn Future<Output = Option<Vec<u8>>> + Send + 'a>>;

    fn paint<'a>(
        &'a self,
        picture: &'a Path,
    ) -> Pin<Box<dyn Future<Output = Option<Previews>> + Send + 'a>>;
}

impl Drive {
    async fn seen(
        &self,
        by: &Invocation,
        person: Option<&str>,
        node: i64,
    ) -> CapabilityResult<Access> {
        let Some(person) = person else {
            return self.access.file_access(by, node).await;
        };
        let person = person_of(by, Some(person))?;
        let holder = (by.tenant.as_str(), by.plugin.as_str());
        let mut found = self.access.access_by_kind(holder, person, &[node]).await?;
        found.remove(&node).ok_or(CapabilityError::NotFound)
    }

    pub async fn picture(
        &self,
        by: &Invocation,
        person: Option<&str>,
        id: &str,
    ) -> CapabilityResult<Vec<u8>> {
        let wanted = node_of(id)?;
        let access = self.seen(by, person, wanted).await?;
        let node = &access.entry.node;
        let not_drawn = || CapabilityError::Invalid("no picture a.cloud can draw".into());
        let is_picture = !node.is_dir && node.mime.starts_with("image/");
        if !is_picture || !self.painter.draws(&node.mime, node.size) {
            return Err(not_drawn());
        }
        let content = node.content().map_err(refused)?;
        if let Some(drawn) = self.painter.kept(content).await {
            return Ok(drawn);
        }
        if self.turns.has_failed(content) {
            return Err(not_drawn());
        }
        let source = self.blobs.store.local(content).await.map_err(refused)?;
        let places = self.painter.places();
        let turn = self.turns.of(by, access.viewer, places).await?;
        if self.turns.has_failed(content) {
            return Err(not_drawn());
        }
        let drawn = self.painter.small(&source, content, &node.mime).await;
        drop(turn);
        let Some(drawn) = drawn else {
            self.turns.failed(content);
            return Err(not_drawn());
        };
        self.seen(by, person, wanted).await?;
        Ok(drawn)
    }

    pub async fn set_preview(
        &self,
        by: &Invocation,
        id: &str,
        (source_id, version): (&str, &str),
        call: &CallBlobs,
    ) -> CapabilityResult<()> {
        let access = self.access.file_access(by, node_of(id)?).await?;
        if access.entry.node.is_dir || !access.is_writable() {
            return Err(CapabilityError::Denied);
        }
        access
            .entry
            .permissions
            .require(Permissions::UPDATE)
            .map_err(refused)?;
        if access.entry.node.etag != version {
            return Err(CapabilityError::Conflict("the version changed".into()));
        }
        let picture = self.blobs.stored(by, source_id, call).await?;
        if picture.size > MAX_PICTURE {
            return Err(CapabilityError::Limit(
                "a preview picture has at most 1 MiB".into(),
            ));
        }
        let source = self
            .blobs
            .store
            .local(&picture.hash)
            .await
            .map_err(refused)?;
        let places = self.painter.places();
        let turn = self.turns.of(by, access.viewer, places).await?;
        let painted = self.painter.paint(&source).await;
        drop(turn);
        let painted = painted.ok_or_else(|| {
            CapabilityError::Invalid("the preview is not a PNG or JPEG picture".into())
        })?;
        let (db, _) = self.access.as_person(access.viewer);
        let mut tx = db.begin();
        keep(&mut tx, access.entry.node.id, version, &painted)
            .await
            .map_err(refused)?;
        tx.commit().await.map_err(refused)?;
        if let Principal::User(user) = by.principal {
            let by = Uploader {
                tenant: &by.tenant,
                plugin: &by.plugin,
                user,
            };
            self.uploads.used_up(by, source_id).await;
        }
        Ok(())
    }
}
