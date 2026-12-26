use std::time::Duration;

use acloud_base::Result;
use laravel::http::client::reqwest::Method;
use laravel::time::Timestamp;

use super::multipart::{between, plain};
use super::{S3BlobStore, not_stored, sign};

impl S3BlobStore {
    pub(super) async fn sweep_parts(&self, older_than: Duration) -> Result<u64> {
        let before = Timestamp::now()
            .checked_sub(older_than)
            .map_err(|error| not_stored(&error.to_string()))?;
        let before = sign::stamp(before);
        let mut aborted = 0;
        for folder in ["blobs/", "pieces/"] {
            let prefix = self.config.prefixed(folder);
            aborted += self.sweep_parts_below(&prefix, &before).await?;
        }
        Ok(aborted)
    }

    async fn sweep_parts_below(&self, prefix: &str, before: &str) -> Result<u64> {
        let mut after = (String::new(), String::new());
        let mut aborted = 0;
        loop {
            let query = [
                ("uploads", ""),
                ("prefix", prefix),
                ("key-marker", &after.0),
                ("upload-id-marker", &after.1),
            ];
            let request = self.request(Method::GET, ("", &query))?;
            let page = self.text_of(request).await?;
            for upload in page.split("<Upload>").skip(1) {
                let (key, id) = (field(upload, "Key")?, field(upload, "UploadId")?);
                let begun = field(upload, "Initiated")?.replace(['-', ':'], "");
                if begun.as_str() < before {
                    aborted += u64::from(self.abort_parts(&key, &id).await.is_ok());
                }
            }
            if between(&page, "<IsTruncated>", "</IsTruncated>") != Some("true") {
                return Ok(aborted);
            }
            let next = (
                field(&page, "NextKeyMarker")?,
                field(&page, "NextUploadIdMarker")?,
            );
            if next == after {
                return Err(not_stored("the list of unfinished uploads does not end"));
            }
            after = next;
        }
    }
}

fn field(text: &str, name: &str) -> Result<String> {
    between(text, &format!("<{name}>"), &format!("</{name}>"))
        .map(plain)
        .ok_or_else(|| not_stored(&format!("the list of unfinished uploads has no {name}")))
}
