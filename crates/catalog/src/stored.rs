use std::collections::HashMap;
use std::sync::{Mutex, PoisonError};

use acloud_api::AppVersionFault;
use acloud_base::{Error, Result};
use acloud_files::blobs::{Blobs, Presence};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PackageFault {
    Damaged,
    Missing,
}

impl PackageFault {
    pub(crate) fn code(self) -> AppVersionFault {
        match self {
            Self::Damaged => AppVersionFault::Damaged,
            Self::Missing => AppVersionFault::Missing,
        }
    }

    pub(crate) fn reason(self) -> &'static str {
        match self {
            Self::Damaged => "the package of this version is damaged",
            Self::Missing => "the package of this version is missing",
        }
    }
}

#[derive(Debug, Default)]
pub struct Intact(Mutex<HashMap<String, Presence>>);

impl Intact {
    pub(crate) async fn fault(&self, blobs: &Blobs, hash: &str) -> Option<PackageFault> {
        let presence = blobs.presence(hash).await;
        match presence {
            Presence::Absent => Some(PackageFault::Missing),
            Presence::Remote | Presence::Unknown => None,
            Presence::File { .. } if self.is_known(hash, presence) => None,
            Presence::File { .. } => match examined(blobs, hash).await {
                Ok(None) => {
                    self.keep(hash, presence);
                    None
                }
                Ok(fault) => fault,
                Err(_) => Some(PackageFault::Damaged),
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

pub(crate) async fn examined(blobs: &Blobs, hash: &str) -> Result<Option<PackageFault>> {
    match blobs.is_intact(hash).await {
        Ok(true) => Ok(None),
        Ok(false) => Ok(Some(PackageFault::Damaged)),
        Err(Error::NotFound) => Ok(Some(PackageFault::Missing)),
        Err(error) => Err(error),
    }
}
