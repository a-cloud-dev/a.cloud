use std::collections::HashMap;
use std::future::Future;
use std::path::Path;
use std::pin::Pin;
use std::sync::{Arc, Mutex, PoisonError};

use tokio::sync::OwnedMutexGuard;

use acloud_files::previews::{Previews, keep};

use crate::files::kinds::person_of;
use crate::files::{Drive, node_of, refused};
use crate::{CallBlobs, Uploader};
use acloud_files::Permissions;
use acloud_rights::{
    Call as Invocation, Error as CapabilityError, Principal, Result as CapabilityResult,
};

const MAX_PICTURE: i64 = 1 << 20;
const MAX_DRAWN_FROM: i64 = 50 << 20;

type Turn = Arc<tokio::sync::Mutex<()>>;

#[derive(Clone, Default)]
pub(super) struct Turns(Arc<Mutex<HashMap<(String, String), Turn>>>);

impl Turns {
    async fn of(&self, by: &Invocation) -> OwnedMutexGuard<()> {
        let app = (by.tenant.clone(), by.plugin.clone());
        let turn = {
            let mut turns = self.0.lock().unwrap_or_else(PoisonError::into_inner);
            turns.entry(app).or_default().clone()
        };
        turn.lock_owned().await
    }
}

pub trait PreviewPainter: Send + Sync {
    fn small<'a>(
        &'a self,
        picture: &'a Path,
        content: &'a str,
    ) -> Pin<Box<dyn Future<Output = Option<Vec<u8>>> + Send + 'a>>;

    fn paint<'a>(
        &'a self,
        picture: &'a Path,
    ) -> Pin<Box<dyn Future<Output = Option<Previews>> + Send + 'a>>;
}

impl Drive {
    pub async fn picture(
        &self,
        by: &Invocation,
        person: Option<&str>,
        id: &str,
    ) -> CapabilityResult<Vec<u8>> {
        let node = node_of(id)?;
        let access = match person {
            Some(person) => {
                let person = person_of(by, Some(person))?;
                let holder = (by.tenant.as_str(), by.plugin.as_str());
                let mut found = self.access.access_by_kind(holder, person, &[node]).await?;
                found.remove(&node).ok_or(CapabilityError::NotFound)?
            }
            None => self.access.file_access(by, node).await?,
        };
        let node = &access.entry.node;
        let not_drawn = || CapabilityError::Invalid("no picture a.cloud can draw".into());
        if node.is_dir || !node.mime.starts_with("image/") || node.size > MAX_DRAWN_FROM {
            return Err(not_drawn());
        }
        let content = node.content().map_err(refused)?;
        let _turn = self.turns.of(by).await;
        let source = self.blobs.store.local(content).await.map_err(refused)?;
        let drawn = self.painter.small(&source, content).await;
        drawn.ok_or_else(not_drawn)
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
        let turn = self.turns.of(by).await;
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
