use std::time::{Duration, SystemTime};

use acloud_base::Result;
use aws_sdk_s3::primitives::DateTime;

use crate::{S3BlobStore, not_stored};

impl S3BlobStore {
    pub(crate) async fn sweep_parts(&self, older_than: Duration) -> Result<u64> {
        let before = SystemTime::now()
            .checked_sub(older_than)
            .ok_or_else(|| not_stored("the age of unfinished uploads is before all time"))?;
        let mut aborted = 0;
        for folder in ["blobs/", "pieces/"] {
            let prefix = self.config.prefixed(folder);
            aborted += self.sweep_parts_below(&prefix, Some(before.into())).await?;
        }
        Ok(aborted)
    }

    pub(crate) async fn abort_all_of(&self, key: &str) -> Result<()> {
        self.sweep_parts_below(key, None).await?;
        Ok(())
    }

    async fn sweep_parts_below(&self, prefix: &str, before: Option<DateTime>) -> Result<u64> {
        let mut after = (None, None);
        let mut aborted = 0;
        loop {
            let listing = self
                .client
                .list_multipart_uploads()
                .bucket(&self.config.bucket)
                .prefix(prefix)
                .set_key_marker(after.0.clone())
                .set_upload_id_marker(after.1.clone());
            let page = self
                .ask(|progress| listing.customize().interceptor(progress).send())
                .await?;
            let is_truncated = page
                .is_truncated
                .ok_or_else(|| not_stored("the answer is no list of unfinished uploads"))?;
            for upload in page.uploads() {
                let (Some(key), Some(id), Some(begun)) =
                    (upload.key(), upload.upload_id(), upload.initiated())
                else {
                    return Err(not_stored(
                        "an unfinished upload lacks its key, id or start",
                    ));
                };
                if before.is_none_or(|before| *begun < before) {
                    aborted += u64::from(self.abort_parts(key, id).await.is_ok());
                }
            }
            if !is_truncated {
                return Ok(aborted);
            }
            let next = (page.next_key_marker, page.next_upload_id_marker);
            if next == after || next.0.is_none() {
                return Err(not_stored("the list of unfinished uploads does not end"));
            }
            after = next;
        }
    }
}
