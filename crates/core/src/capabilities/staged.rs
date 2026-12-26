use std::path::Path;

use tempfile::NamedTempFile;
use tokio::fs::File;
use tokio::io::AsyncWriteExt;

use super::blobs::{PluginBlob, broken};
use super::reservations::Reservation;
use super::{Capabilities, CapabilityError, CapabilityResult};
use crate::secret::{random_token, unix_now};
use acloud_files::blobs::StoredBlob;

const INSERT: &str = "INSERT INTO plugin_blobs
    (id, tenant, plugin_id, blob, name, media_type, size, created_at, uploaded_by)
    VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)";

const MAX_NAME: usize = 255;
const MAX_MEDIA_TYPE: usize = 127;
pub const MAX_UPLOAD_BYTES: u64 = 256 * 1024 * 1024;

pub struct BlobUpload {
    file: File,
    staged: NamedTempFile,
    name: String,
    media_type: String,
    size: u64,
    reservation: Option<Reservation>,
}

pub(super) struct Joined {
    stored: StoredBlob,
    name: String,
    media_type: String,
    size: u64,
    _reservation: Option<Reservation>,
}

fn is_label(text: &str, longest: usize) -> bool {
    !text.is_empty() && text.len() <= longest && !text.chars().any(char::is_control)
}

impl BlobUpload {
    fn start_in(directory: &Path, name: &str, media_type: &str) -> CapabilityResult<Self> {
        if !is_label(name, MAX_NAME) || !is_label(media_type, MAX_MEDIA_TYPE) {
            return Err(CapabilityError::Invalid(
                "a blob has a name and a media type".into(),
            ));
        }
        let staged = NamedTempFile::new_in(directory).map_err(broken)?;
        let file = File::from_std(staged.reopen().map_err(broken)?);
        Ok(Self {
            file,
            staged,
            name: name.to_owned(),
            media_type: media_type.to_owned(),
            size: 0,
            reservation: None,
        })
    }

    pub(super) fn reserving(self, reservation: Reservation) -> Self {
        Self {
            reservation: Some(reservation),
            ..self
        }
    }

    pub(super) fn size(&self) -> u64 {
        self.size
    }

    pub async fn write(&mut self, chunk: &[u8]) -> CapabilityResult<()> {
        let size = self.size.saturating_add(chunk.len() as u64);
        if size > MAX_UPLOAD_BYTES {
            return Err(CapabilityError::Limit("a blob is 256 MiB at most".into()));
        }
        if let Some(reservation) = &mut self.reservation {
            reservation.grow(chunk.len())?;
        }
        self.file.write_all(chunk).await.map_err(broken)?;
        self.size = size;
        Ok(())
    }
}

impl Joined {
    pub(super) async fn record<'e>(
        &self,
        db: impl sqlx::PgExecutor<'e>,
        (tenant, plugin): (&str, &str),
        uploaded_by: Option<i64>,
    ) -> CapabilityResult<PluginBlob> {
        let id = random_token(32);
        sqlx::query(INSERT)
            .bind(&id)
            .bind(tenant)
            .bind(plugin)
            .bind(&self.stored.hash)
            .bind(&self.name)
            .bind(&self.media_type)
            .bind(self.stored.size)
            .bind(unix_now())
            .bind(uploaded_by)
            .execute(db)
            .await?;
        Ok(PluginBlob {
            id,
            name: self.name.clone(),
            media_type: self.media_type.clone(),
            size: self.size,
        })
    }
}

impl Capabilities {
    pub fn start_upload(&self, name: &str, media_type: &str) -> CapabilityResult<BlobUpload> {
        BlobUpload::start_in(&self.blobs()?.staging_directory(), name, media_type)
    }

    pub(super) async fn store_upload(
        &self,
        scope: (&str, &str),
        uploaded_by: Option<i64>,
        upload: BlobUpload,
    ) -> CapabilityResult<PluginBlob> {
        let joined = self.join_upload(upload).await?;
        joined.record(&self.db, scope, uploaded_by).await
    }

    pub(super) async fn join_upload(&self, mut upload: BlobUpload) -> CapabilityResult<Joined> {
        upload.file.flush().await.map_err(broken)?;
        let part = upload.staged.path().to_path_buf();
        let stored = self.blobs()?.adopt(&[part], None).await.map_err(broken)?;
        Ok(Joined {
            stored,
            name: upload.name,
            media_type: upload.media_type,
            size: upload.size,
            _reservation: upload.reservation,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::BlobUpload;

    #[tokio::test]
    async fn an_upload_waits_in_the_directory_of_the_blob_store() {
        let directory = tempfile::tempdir().expect("a directory");
        let mut upload =
            BlobUpload::start_in(directory.path(), "a.bin", "application/octet-stream")
                .expect("an upload");

        upload.write(b"four").await.expect("written");

        assert_eq!(upload.staged.path().parent(), Some(directory.path()));
    }
}
