use acloud_core::capabilities::covering::files_open_from;
use acloud_files::Entry;
use acloud_rights::{Error as CapabilityError, Result as CapabilityResult};

use super::consent::{may_be_given, record_gift};
use super::{FileGifts, FileGrant, Giving, refused};

impl FileGifts {
    pub async fn handed_on(
        &self,
        person: i64,
        from: Option<Giving<'_>>,
        zone: &str,
        nodes: &[i64],
    ) -> CapabilityResult<Vec<Entry>> {
        let is_open = {
            let mut c = self.access.db.acquire().await?;
            files_open_from(&mut c, zone).await.map_err(refused)?
        };
        if !is_open {
            return Err(CapabilityError::Denied);
        }
        if let Some(from) = from {
            for node in nodes {
                self.for_viewer(from, *node).await?;
            }
        }
        let seen = self.access.seen(person, nodes).await?;
        nodes
            .iter()
            .map(|node| {
                let mut entries = seen.iter();
                let found =
                    entries.find(|entry| entry.node.id == *node && may_be_given(entry, true));
                found.cloned().ok_or(CapabilityError::NotFound)
            })
            .collect()
    }

    pub async fn link_begun(
        &self,
        by: Giving<'_>,
        entries: &[Entry],
    ) -> CapabilityResult<Vec<(i64, bool)>> {
        if !self.holds_files(by).await? {
            return Err(CapabilityError::Denied);
        }
        let mut tx = self.access.db.begin().await?;
        let mut linked = Vec::with_capacity(entries.len());
        for entry in entries {
            let wanted = FileGrant {
                node: entry.node.id,
                can_write: false,
            };
            let (given, is_new) = record_gift(&mut tx, by, wanted, false).await?;
            linked.push((given.node, is_new));
        }
        tx.commit().await?;
        Ok(linked)
    }
}
