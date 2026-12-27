use std::io::ErrorKind;
use std::ops::Range;

use acloud_base::{Error, Result};
use futures_util::StreamExt;
use tokio::fs::File;

use super::{BlobStream, Blobs, Name, ReadShare};
use crate::pipeline::read_range;

impl Blobs {
    pub async fn read(&self, hash: &str, range: Range<u64>) -> Result<BlobStream> {
        self.opened_range(hash, range, None).await
    }

    pub async fn read_for(
        &self,
        share: ReadShare,
        hash: &str,
        range: Range<u64>,
    ) -> Result<BlobStream> {
        self.opened_range(hash, range, Some(share)).await
    }

    async fn opened_range(
        &self,
        hash: &str,
        range: Range<u64>,
        share: Option<ReadShare>,
    ) -> Result<BlobStream> {
        match File::open(self.path(hash)?).await {
            Err(error) if error.kind() == ErrorKind::NotFound => {}
            opened => return Ok(read_range(opened?.into_std().await, range, share)),
        }
        let (remote, copies) = self.remote.as_ref().ok_or(Error::NotFound)?;
        if range.is_empty() {
            return Ok(Box::pin(futures_util::stream::empty()));
        }
        let Some(copy) = copies.held(hash).await? else {
            return remote.store.read(Name::Blob(hash), range).await;
        };
        let file = File::open(&copy).await?.into_std().await;
        let parts = read_range(file, range, share);
        Ok(Box::pin(parts.inspect(move |_| {
            let _in_use = &copy;
        })))
    }
}
