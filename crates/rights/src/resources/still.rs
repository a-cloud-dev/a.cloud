use sqlx::PgConnection;

use super::{Asker, Change, Resource, Resources, owned};
use crate::{Call, Error, Result};

const OWNER: &str = "@owner";
const MANAGER: &str = "@manager";

impl Resources {
    pub(super) async fn mine_on(
        &self,
        connection: &mut PgConnection,
        invocation: &Call,
        asker: Asker,
        resource: &Resource,
    ) -> Result<Vec<String>> {
        let declared = self
            .declared(connection, invocation, &resource.kind)
            .await?;
        let standing = self
            .standing(connection, invocation, resource, asker.person)
            .await?;
        let held = standing.held(connection, asker.person).await?;
        let mut mine: Vec<String> = declared
            .actions()
            .iter()
            .filter(|action| held.may(action))
            .cloned()
            .collect();
        mine.extend(held.is_owner().then(|| OWNER.to_owned()));
        mine.extend(held.may_manage().then(|| MANAGER.to_owned()));
        Ok(mine)
    }

    pub async fn require_still(&self, invocation: &Call, change: &Change) -> Result<()> {
        let own = || change.resources.iter().filter(|one| one.left.is_none());
        if own().next().is_none() {
            return Ok(());
        }
        let asker = self.asker(invocation).await?;
        if change.directory && !asker.has_directory {
            return Err(Error::Denied);
        }
        let mut connection = self.db.acquire().await?;
        for touched in own().filter(|one| !one.before.is_null()) {
            let resource = owned(invocation, &touched.kind, &touched.id);
            let now = self
                .mine_on(&mut connection, invocation, asker, &resource)
                .await?;
            if !touched.mine.iter().all(|right| now.contains(right)) {
                return Err(Error::Denied);
            }
        }
        Ok(())
    }
}
