use std::path::Path;

use acloud_base::Result;
use acloud_files::blobs::{BoxFuture, Name, Parts};
use futures_util::StreamExt;
use laravel::http::client::reqwest::{Method, RequestBuilder};
use percent_encoding::utf8_percent_encode;

use super::{PATH_ENCODE, S3BlobStore, not_stored, stall};

const MAX_ANSWER_BYTES: usize = 1024 * 1024;

pub(super) struct Upload {
    store: S3BlobStore,
    key: String,
    id: String,
    listed: String,
    parts: u32,
    is_open: bool,
}

impl S3BlobStore {
    pub(super) async fn begin_parts(&self, name: Name<'_>) -> Result<Upload> {
        let key = self.config.object_key(name);
        let request = self.request(Method::POST, (&key, &[("uploads", "")]))?;
        let answer = self.text_of(request).await?;
        let id = between(&answer, "<UploadId>", "</UploadId>")
            .ok_or_else(|| not_stored("the store named no multipart upload"))?;
        Ok(Upload {
            store: self.clone(),
            key,
            id: plain(id),
            listed: String::new(),
            parts: 0,
            is_open: true,
        })
    }

    pub(super) async fn copy_in_parts(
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
            let range = format!("bytes={start}-{}", end - 1);
            upload.copy(&source, &range).await?;
            start = end;
        }
        upload.complete().await
    }

    pub(super) async fn abort_parts(&self, key: &str, id: &str) -> Result<()> {
        self.remove((key, &[("uploadId", id)])).await
    }

    pub(super) async fn text_of(&self, request: RequestBuilder) -> Result<String> {
        let response = stall::answer(request.send(), self.idle)
            .await
            .map_err(|reason| not_stored(&reason))?;
        let status = response.status();
        if !status.is_success() {
            return Err(not_stored(&format!("multipart answered {status}")));
        }
        let mut parts = stall::download(response, self.idle);
        let mut text = Vec::new();
        while let Some(part) = parts.next().await {
            text.extend_from_slice(&part.map_err(|error| not_stored(&error.to_string()))?);
            if text.len() > MAX_ANSWER_BYTES {
                return Err(not_stored("the answer of the store is too long"));
            }
        }
        Ok(String::from_utf8_lossy(&text).into_owned())
    }
}

impl Upload {
    fn next(&self) -> String {
        (self.parts + 1).to_string()
    }

    fn list(&mut self, tag: &str) {
        self.parts += 1;
        self.listed.push_str(&format!(
            "<Part><PartNumber>{}</PartNumber><ETag>{}</ETag></Part>",
            self.parts,
            tag.replace('&', "&amp;").replace('<', "&lt;")
        ));
    }

    async fn copy(&mut self, source: &str, range: &str) -> Result<()> {
        let number = self.next();
        let query = [("partNumber", number.as_str()), ("uploadId", &self.id)];
        let amz = [
            ("x-amz-copy-source", source),
            ("x-amz-copy-source-range", range),
        ];
        let request = self
            .store
            .request_with(Method::PUT, (&self.key, &query), &amz)?;
        let answer = self.store.text_of(request).await?;
        let tag = between(&answer, "<ETag>", "</ETag>")
            .ok_or_else(|| not_stored("a part was copied without a tag"))?;
        self.list(&plain(tag));
        Ok(())
    }

    async fn complete(&mut self) -> Result<()> {
        let query = [("uploadId", self.id.as_str())];
        let request = self
            .store
            .request(Method::POST, (&self.key, &query))?
            .body(format!(
                "<CompleteMultipartUpload>{}</CompleteMultipartUpload>",
                self.listed
            ));
        let answer = self.store.text_of(request).await?;
        if !answer.contains("<CompleteMultipartUploadResult") {
            let code = between(&answer, "<Code>", "</Code>").unwrap_or("unknown");
            return Err(not_stored(&format!("completing the parts failed: {code}")));
        }
        self.is_open = false;
        Ok(())
    }
}

impl Parts for Upload {
    fn send<'a>(&'a mut self, file: &'a Path) -> BoxFuture<'a, Result<()>> {
        Box::pin(async move {
            let number = self.next();
            let query = [("partNumber", number.as_str()), ("uploadId", &self.id)];
            let tag = self.store.send((&self.key, &query), file).await?;
            self.list(&tag);
            Ok(())
        })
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

pub(super) fn between<'a>(text: &'a str, open: &str, close: &str) -> Option<&'a str> {
    let (_, rest) = text.split_once(open)?;
    rest.split_once(close).map(|(inside, _)| inside)
}

pub(super) fn plain(text: &str) -> String {
    text.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&amp;", "&")
}
