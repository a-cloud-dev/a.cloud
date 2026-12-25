use std::path::Path;

use acloud_base::Result;
use futures_util::TryStreamExt;
use laravel::http::client::reqwest::{self, Method};

use super::{EMPTY_SHA256, S3BlobStore, UNSIGNED_PAYLOAD, not_stored, stall};

const MAX_PARTS: u64 = 10_000;

impl S3BlobStore {
    pub(super) async fn upload_in_parts(&self, key: &str, file: &Path, length: u64) -> Result<()> {
        let upload = self.begin_parts(key).await?;
        let finished = self.send_parts(key, &upload, file, length).await;
        if finished.is_err()
            && let Err(error) = self.abort_parts(key, &upload).await
        {
            tracing::warn!(%error, "an unfinished multipart upload stays in the blob store");
        }
        finished
    }

    async fn begin_parts(&self, key: &str) -> Result<String> {
        let request = self.request(Method::POST, (key, &[("uploads", "")]), EMPTY_SHA256)?;
        let answer = self.text_of(request).await?;
        between(&answer, "<UploadId>", "</UploadId>")
            .map(str::to_owned)
            .ok_or_else(|| not_stored("the store named no multipart upload"))
    }

    async fn send_parts(&self, key: &str, upload: &str, file: &Path, length: u64) -> Result<()> {
        let size = self.part_bytes.max(length.div_ceil(MAX_PARTS));
        let mut listed = String::new();
        for (number, start) in (1_u64..).zip((0..length).step_by(usize_of(size)?)) {
            let number = number.to_string();
            let query = [("partNumber", number.as_str()), ("uploadId", upload)];
            let part = (start, size.min(length - start));
            let response = self.send((key, &query), file, part).await?;
            let tag = response
                .headers()
                .get("etag")
                .and_then(|value| value.to_str().ok())
                .ok_or_else(|| not_stored("the store gave a part no tag"))?;
            listed.push_str(&format!(
                "<Part><PartNumber>{number}</PartNumber><ETag>{}</ETag></Part>",
                tag.replace('&', "&amp;").replace('<', "&lt;")
            ));
        }
        self.complete_parts(key, upload, &listed).await
    }

    async fn complete_parts(&self, key: &str, upload: &str, listed: &str) -> Result<()> {
        let request = self
            .request(
                Method::POST,
                (key, &[("uploadId", upload)]),
                UNSIGNED_PAYLOAD,
            )?
            .body(format!(
                "<CompleteMultipartUpload>{listed}</CompleteMultipartUpload>"
            ));
        let answer = self.text_of(request).await?;
        if answer.contains("<Error>") {
            let code = between(&answer, "<Code>", "</Code>").unwrap_or("unknown");
            return Err(not_stored(&format!("completing the parts failed: {code}")));
        }
        Ok(())
    }

    async fn abort_parts(&self, key: &str, upload: &str) -> Result<()> {
        let request = self.request(Method::DELETE, (key, &[("uploadId", upload)]), EMPTY_SHA256)?;
        self.text_of(request).await.map(drop)
    }

    async fn text_of(&self, request: reqwest::RequestBuilder) -> Result<String> {
        let response = stall::answer(request.send(), self.idle)
            .await
            .map_err(|reason| not_stored(&reason))?;
        if !response.status().is_success() {
            return Err(not_stored(&format!(
                "multipart answered {}",
                response.status()
            )));
        }
        let parts: Vec<_> = stall::download(response, self.idle)
            .try_collect()
            .await
            .map_err(|error| not_stored(&error.to_string()))?;
        Ok(String::from_utf8_lossy(&parts.concat()).into_owned())
    }
}

fn usize_of(size: u64) -> Result<usize> {
    usize::try_from(size).map_err(|_| not_stored("a part is too large for this machine"))
}

fn between<'a>(text: &'a str, open: &str, close: &str) -> Option<&'a str> {
    let (_, rest) = text.split_once(open)?;
    rest.split_once(close).map(|(inside, _)| inside)
}
