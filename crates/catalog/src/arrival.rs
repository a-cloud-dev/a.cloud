use acloud_apps::DEFAULT_COMPONENT_SCOPE;
use acloud_base::{Db, Result};
use acloud_rights::Refusals;

use super::agreed::Answer;

pub struct Arrival {
    revision: i64,
    refused: Refusals,
}

impl Arrival {
    pub async fn read(db: &Db) -> Result<Self> {
        let mut snapshot = db.snapshot().await?;
        let c = snapshot.conn().await?;
        let (revision, _) = acloud_apps::current(c, DEFAULT_COMPONENT_SCOPE).await?;
        let refused = acloud_rights::refusals(c, DEFAULT_COMPONENT_SCOPE).await?;
        Ok(Self { revision, refused })
    }

    #[must_use]
    pub fn carried_to(&self, now: &Self, answer: Answer) -> Answer {
        let was_current = answer.revision == self.revision;
        if was_current && self.refused == now.refused {
            Answer {
                revision: now.revision,
                ..answer
            }
        } else {
            answer
        }
    }
}
