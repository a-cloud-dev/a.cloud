use std::ops::Range;
use std::path::Path;

use acloud_base::Result;
use acloud_files::blobs::{BoxFuture, Name, Parts};
use aws_sdk_s3::types::{CompletedMultipartUpload, CompletedPart};
use percent_encoding::{AsciiSet, NON_ALPHANUMERIC, utf8_percent_encode};

use crate::{S3BlobStore, not_stored};

const PATH_ENCODE: &AsciiSet = &NON_ALPHANUMERIC
    .remove(b'-')
    .remove(b'_')
    .remove(b'.')
    .remove(b'~')
    .remove(b'/');

pub(crate) struct Upload {
    store: S3BlobStore,
    key: String,
    id: String,
    parts: Vec<CompletedPart>,
    bytes: u64,
    is_open: bool,
}

impl S3BlobStore {
    pub(crate) async fn begin_parts(&self, name: Name<'_>) -> Result<Upload> {
        let key = self.config.object_key(name);
        let begin = self
            .client
            .create_multipart_upload()
            .bucket(&self.config.bucket)
            .key(&key);
        let begun = self
            .ask(|progress| begin.customize().interceptor(progress).send())
            .await?;
        let id = begun
            .upload_id
            .ok_or_else(|| not_stored("the store named no multipart upload"))?;
        Ok(Upload {
            store: self.clone(),
            key,
            id,
            parts: Vec::new(),
            bytes: 0,
            is_open: true,
        })
    }

    pub(crate) async fn copy_in_parts(
        &self,
        from: Name<'_>,
        to: Name<'_>,
        size: u64,
    ) -> Result<()> {
        let source = format!("{}/{}", self.config.bucket, self.config.object_key(from));
        let source = utf8_percent_encode(&source, PATH_ENCODE).to_string();
        let mut upload = self.begin_parts(to).await?;
        let mut start = 0;
        while start < size {
            let end = size.min(start + self.copy_part_bytes);
            upload.copy(&source, start..end).await?;
            start = end;
        }
        upload.complete().await
    }

    pub(crate) async fn abort_parts(&self, key: &str, id: &str) -> Result<()> {
        let abort = self
            .client
            .abort_multipart_upload()
            .bucket(&self.config.bucket)
            .key(key)
            .upload_id(id);
        self.remove(|progress| abort.customize().interceptor(progress).send())
            .await
    }
}

impl Upload {
    fn next(&self) -> Result<i32> {
        i32::try_from(self.parts.len() + 1).map_err(|error| not_stored(&error.to_string()))
    }

    fn list(&mut self, number: i32, tag: String, bytes: u64) {
        let part = CompletedPart::builder().part_number(number).e_tag(tag);
        self.parts.push(part.build());
        self.bytes += bytes;
    }

    async fn send_part(&mut self, file: &Path) -> Result<()> {
        let number = self.next()?;
        let (body, payload, bytes) = self.store.body_of(file).await?;
        let part = self
            .store
            .client
            .upload_part()
            .bucket(&self.store.config.bucket)
            .key(&self.key)
            .upload_id(&self.id)
            .part_number(number)
            .body(body);
        let taken = self
            .store
            .ask(|progress| {
                let progress = progress.signing(payload);
                part.customize().interceptor(progress).send()
            })
            .await?;
        let tag = taken
            .e_tag
            .ok_or_else(|| not_stored("a part was answered without a tag"))?;
        self.list(number, tag, bytes);
        Ok(())
    }

    async fn copy(&mut self, source: &str, bytes: Range<u64>) -> Result<()> {
        let number = self.next()?;
        let part = self
            .store
            .client
            .upload_part_copy()
            .bucket(&self.store.config.bucket)
            .key(&self.key)
            .upload_id(&self.id)
            .part_number(number)
            .copy_source(source)
            .copy_source_range(format!("bytes={}-{}", bytes.start, bytes.end - 1));
        let copied = self
            .store
            .ask(|progress| part.customize().interceptor(progress).send())
            .await?;
        let tag = copied
            .copy_part_result
            .and_then(|part| part.e_tag)
            .ok_or_else(|| not_stored("a part was copied without a tag"))?;
        self.list(number, tag, bytes.end - bytes.start);
        Ok(())
    }

    async fn complete(&mut self) -> Result<()> {
        let parts = CompletedMultipartUpload::builder()
            .set_parts(Some(self.parts.clone()))
            .build();
        let complete = self
            .store
            .client
            .complete_multipart_upload()
            .bucket(&self.store.config.bucket)
            .key(&self.key)
            .upload_id(&self.id)
            .multipart_upload(parts);
        let completed = self
            .store
            .ask(|progress| complete.customize().interceptor(progress).send())
            .await;
        self.store.require_size(&self.key, self.bytes).await?;
        self.is_open = completed.is_err();
        Ok(())
    }
}

impl Parts for Upload {
    fn send<'a>(&'a mut self, file: &'a Path) -> BoxFuture<'a, Result<()>> {
        Box::pin(self.send_part(file))
    }

    fn finish(&mut self) -> BoxFuture<'_, Result<()>> {
        Box::pin(self.complete())
    }
}

impl Drop for Upload {
    fn drop(&mut self) {
        let Ok(runtime) = tokio::runtime::Handle::try_current() else {
            return;
        };
        if !self.is_open {
            return;
        }
        let store = self.store.clone();
        let (key, id) = (std::mem::take(&mut self.key), std::mem::take(&mut self.id));
        runtime.spawn(async move {
            if let Err(error) = store.abort_parts(&key, &id).await {
                tracing::warn!(%error, "the parts of a broken upload stay until the next sweep");
            }
        });
    }
}
