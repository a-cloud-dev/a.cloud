use acloud_core::capabilities::covering::files_open_from;
use acloud_files::Entry;
use acloud_rights::{Error as CapabilityError, Result as CapabilityResult};

use super::consent::may_be_given;
use super::{FileGifts, Giving, refused};

impl FileGifts {
    pub async fn handed_on(
        &self,
        person: i64,
        from: Option<Giving<'_>>,
        zone: &str,
        node: i64,
    ) -> CapabilityResult<Entry> {
        let is_open = {
            let mut c = self.access.db.acquire().await?;
            files_open_from(&mut c, zone).await.map_err(refused)?
        };
        if !is_open {
            return Err(CapabilityError::Denied);
        }
        if let Some(from) = from {
            self.for_viewer(from, node).await?;
        }
        let seen = self.access.seen(person, &[node]).await?;
        seen.into_iter()
            .find(|entry| may_be_given(entry, true))
            .ok_or(CapabilityError::NotFound)
    }
}
