use std::collections::HashSet;

use super::{Kind, Search};
use crate::Result;
use crate::capabilities::visible_entries;
use crate::secret::unix_now;

const FILES: &str = "SELECT n.id FROM nodes n
    WHERE n.id = ANY($2) AND n.parent_id IS NOT NULL AND n.trashed_at IS NULL
      AND node_is_reachable(n.id)
      AND (n.owner_id = $1 OR share_bits($1, n.id, $3) > 0)";
const PEOPLE: &str =
    "SELECT u.id FROM users u WHERE u.id = ANY($2) AND NOT u.is_disabled AND NOT u.is_team";
impl Search {
    pub async fn verify(&self, kind: Kind, user: i64, ids: &[i64]) -> Result<HashSet<i64>> {
        if ids.is_empty() {
            return Ok(HashSet::new());
        }
        let query = match kind {
            Kind::File => sqlx::query_scalar(FILES)
                .bind(user)
                .bind(ids)
                .bind(unix_now()),
            Kind::Person => sqlx::query_scalar(PEOPLE).bind(user).bind(ids),
            Kind::Plugin => return visible_entries(&self.db, user, ids).await,
        };
        Ok(query.fetch_all(&self.db).await?.into_iter().collect())
    }
}
