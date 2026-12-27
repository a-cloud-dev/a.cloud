use std::collections::HashMap;
use std::sync::{Mutex, PoisonError};

use acloud_api::AppVersionFault;
use acloud_base::{Error, Result};
use acloud_files::blobs::{Blobs, Presence};

#[derive(Debug, Default)]
pub struct Intact(Mutex<HashMap<String, Presence>>);

impl Intact {
    pub(crate) async fn fault(&self, blobs: &Blobs, hash: &str) -> Option<AppVersionFault> {
        let presence = blobs.presence(hash).await;
        match presence {
            Presence::Absent => Some(AppVersionFault::Missing),
            Presence::Remote | Presence::Unknown => None,
            Presence::File { .. } if self.is_known(hash, presence) => None,
            Presence::File { .. } => match examined(blobs, hash).await {
                Ok(None) => {
                    self.keep(hash, presence);
                    None
                }
                Ok(fault) => fault,
                Err(_) => Some(AppVersionFault::Damaged),
            },
        }
    }

    fn is_known(&self, hash: &str, presence: Presence) -> bool {
        let kept = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        kept.get(hash) == Some(&presence)
    }

    fn keep(&self, hash: &str, presence: Presence) {
        let mut kept = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        kept.insert(hash.to_owned(), presence);
    }
}

pub(crate) async fn examined(blobs: &Blobs, hash: &str) -> Result<Option<AppVersionFault>> {
    match blobs.is_intact(hash).await {
        Ok(true) => Ok(None),
        Ok(false) => Ok(Some(AppVersionFault::Damaged)),
        Err(Error::NotFound) => Ok(Some(AppVersionFault::Missing)),
        Err(error) => Err(error),
    }
}
