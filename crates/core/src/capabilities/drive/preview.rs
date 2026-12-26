use std::future::Future;
use std::path::Path;
use std::pin::Pin;

use acloud_base::Db;
use acloud_files::previews::{Previews, keep};

use super::super::{Capabilities, CapabilityError, CapabilityResult, Invocation, Principal};
use super::{node_of, refused};
use crate::capabilities::{CallBlobs, Uploader};
use acloud_files::Permissions;

const MAX_PICTURE: i64 = 1 << 20;

pub trait PreviewPainter: Send + Sync {
    fn paint<'a>(
        &'a self,
        picture: &'a Path,
    ) -> Pin<Box<dyn Future<Output = Option<Previews>> + Send + 'a>>;
}

impl Capabilities {
    pub async fn set_preview(
        &self,
        invocation: &Invocation,
        id: &str,
        (source_id, version): (&str, &str),
        call: &CallBlobs,
    ) -> CapabilityResult<()> {
        let access = self.file_access(invocation, node_of(id)?).await?;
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
        let picture = self.blobs.stored(invocation, source_id, call).await?;
        if picture.size > MAX_PICTURE {
            return Err(CapabilityError::Limit(
                "a preview picture has at most 1 MiB".into(),
            ));
        }
        let painter = self
            .painter
            .as_deref()
            .ok_or(CapabilityError::Unavailable)?;
        let source = self
            .blobs
            .store()?
            .local(&picture.hash)
            .await
            .map_err(refused)?;
        let painted = painter.paint(&source).await.ok_or_else(|| {
            CapabilityError::Invalid("the preview is not a PNG or JPEG picture".into())
        })?;
        let mut tx = Db::new(self.db.clone()).begin();
        keep(&mut tx, access.entry.node.id, version, &painted)
            .await
            .map_err(refused)?;
        tx.commit().await.map_err(refused)?;
        if let Principal::User(user) = invocation.principal {
            let by = Uploader {
                tenant: &invocation.tenant,
                plugin: &invocation.plugin,
                user,
            };
            self.uploads.used_up(by, source_id).await;
        }
        Ok(())
    }

    pub fn with_preview_painter(self, painter: std::sync::Arc<dyn PreviewPainter>) -> Self {
        Self {
            painter: Some(painter),
            ..self
        }
    }
}
