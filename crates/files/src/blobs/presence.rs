use std::io::ErrorKind;
use std::time::{Duration, SystemTime};

use acloud_base::{Error, Result};
use futures_util::TryStreamExt;
use tokio::fs;
use tokio::time::timeout;

use super::Blobs;

const ANSWER_WITHIN: Duration = Duration::from_secs(2);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Presence {
    File { size: u64, changed: SystemTime },
    Remote,
    Absent,
    Unknown,
}

impl Blobs {
    pub async fn presence(&self, hash: &str) -> Presence {
        match self.found(hash).await {
            Ok(presence) => presence,
            Err(error) => {
                tracing::warn!(hash, %error, "could not tell whether a blob is stored");
                Presence::Unknown
            }
        }
    }

    async fn found(&self, hash: &str) -> Result<Presence> {
        match fs::metadata(self.path(hash)?).await {
            Ok(file) => {
                return Ok(Presence::File {
                    size: file.len(),
                    changed: file.modified()?,
                });
            }
            Err(error) if error.kind() != ErrorKind::NotFound => return Err(error.into()),
            Err(_) => {}
        }
        match timeout(ANSWER_WITHIN, self.read(hash, 0..1)).await {
            Ok(Ok(_)) => Ok(Presence::Remote),
            Ok(Err(Error::NotFound)) => Ok(Presence::Absent),
            Ok(Err(error)) => Err(error),
            Err(_) => Err(Error::Storage { is_write: false }),
        }
    }

    pub async fn is_intact(&self, hash: &str) -> Result<bool> {
        let mut content = self.whole(hash).await?;
        let mut hasher = blake3::Hasher::new();
        loop {
            match content.try_next().await {
                Ok(Some(part)) => hasher.update(&part),
                Ok(None) => return Ok(hasher.finalize().to_hex().as_str() == hash),
                Err(error) => {
                    tracing::warn!(hash, %error, "a blob cannot be read to its end");
                    return Ok(false);
                }
            };
        }
    }
}
