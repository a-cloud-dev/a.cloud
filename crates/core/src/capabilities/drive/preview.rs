use super::super::{CapabilityError, CapabilityResult, Invocation, Principal};
use super::{Drive, node_of, refused};
use crate::capabilities::{CallBlobs, Uploader};
use crate::files::Permissions;

const MAX_PICTURE: i64 = 1 << 20;

impl Drive {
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
        let painted = self.painter.paint(&source).await.ok_or_else(|| {
            CapabilityError::Invalid("the preview is not a PNG or JPEG picture".into())
        })?;
        self.access
            .files
            .keep_preview(access.entry.node.id, version, painted)
            .await
            .map_err(refused)?;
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
