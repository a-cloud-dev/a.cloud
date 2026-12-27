use std::path::Path;

use acloud_base::{Error, Result};
use futures_util::StreamExt;

use super::{Blobs, StoredBlob, opened};

impl Blobs {
    pub async fn adopt(&self, file: &Path) -> Result<StoredBlob> {
        let (stored, ()) = self.store(opened(file).await?, None, ()).await?;
        Ok(stored)
    }

    pub async fn grown(&self, (start, kept): (&str, u64), end: &StoredBlob) -> Result<StoredBlob> {
        let added = end.size.unsigned_abs();
        let start = self.read(start, 0..kept).await?;
        let body = start.chain(self.read(&end.hash, 0..added).await?);
        let (stored, ()) = self.store(body, None, ()).await?;
        if stored.size.unsigned_abs() != kept.saturating_add(added) {
            return Err(Error::invalid("blob", "shorter than what is kept"));
        }
        Ok(stored)
    }
}
