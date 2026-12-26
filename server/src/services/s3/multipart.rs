use std::path::Path;

use acloud_base::Result;
use futures_util::StreamExt;
use laravel::http::client::reqwest::{Method, RequestBuilder};

use super::{S3BlobStore, not_stored, stall};

const MAX_PARTS: u64 = 10_000;
const MAX_ANSWER_BYTES: usize = 1024 * 1024;

struct Parts {
    store: S3BlobStore,
    key: String,
    id: String,
    is_open: bool,
}

impl S3BlobStore {
    pub(super) async fn upload_in_parts(&self, key: &str, file: &Path, length: u64) -> Result<()> {
        let mut parts = self.begin_parts(key).await?;
        let sent = parts.send(file, length).await;
        if sent.is_err() {
            parts.discard().await;
        }
        parts.is_open = false;
        sent
    }

    async fn begin_parts(&self, key: &str) -> Result<Parts> {
        let request = self.request(Method::POST, (key, &[("uploads", "")]))?;
        let answer = self.text_of(request).await?;
        let id = between(&answer, "<UploadId>", "</UploadId>")
            .ok_or_else(|| not_stored("the store named no multipart upload"))?;
        Ok(Parts {
            store: self.clone(),
            key: key.to_owned(),
            id: plain(id),
            is_open: true,
        })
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

impl Parts {
    async fn send(&self, file: &Path, length: u64) -> Result<()> {
        let size = self.store.part_bytes.max(length.div_ceil(MAX_PARTS));
        let mut listed = String::new();
        let mut start = 0;
        for number in 1..=length.div_ceil(size) {
            let part = (start, size.min(length - start));
            let tag = self.send_one(&number.to_string(), file, part).await?;
            listed.push_str(&format!(
                "<Part><PartNumber>{number}</PartNumber><ETag>{}</ETag></Part>",
                tag.replace('&', "&amp;").replace('<', "&lt;")
            ));
            start += size;
        }
        self.complete(&listed).await
    }

    async fn send_one(&self, number: &str, file: &Path, part: (u64, u64)) -> Result<String> {
        let query = [("partNumber", number), ("uploadId", &self.id)];
        self.store.send((&self.key, &query), file, part).await
    }

    async fn complete(&self, listed: &str) -> Result<()> {
        let query = [("uploadId", self.id.as_str())];
        let request = self
            .store
            .request(Method::POST, (&self.key, &query))?
            .body(format!(
                "<CompleteMultipartUpload>{listed}</CompleteMultipartUpload>"
            ));
        let answer = self.store.text_of(request).await?;
        if !answer.contains("<CompleteMultipartUploadResult") {
            let code = between(&answer, "<Code>", "</Code>").unwrap_or("unknown");
            return Err(not_stored(&format!("completing the parts failed: {code}")));
        }
        Ok(())
    }

    async fn discard(&self) {
        if let Err(error) = self.store.abort_parts(&self.key, &self.id).await {
            tracing::warn!(%error, "the parts of a broken upload stay until the next sweep");
        }
    }
}

impl Drop for Parts {
    fn drop(&mut self) {
        let Ok(runtime) = tokio::runtime::Handle::try_current() else {
            return;
        };
        if !std::mem::take(&mut self.is_open) {
            return;
        }
        let abandoned = Self {
            store: self.store.clone(),
            key: std::mem::take(&mut self.key),
            id: std::mem::take(&mut self.id),
            is_open: false,
        };
        runtime.spawn(async move { abandoned.discard().await });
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
