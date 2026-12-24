use std::collections::HashSet;

use super::{Kind, Search};
use crate::Result;
use crate::capabilities::visible_entries;
use crate::secret::unix_now;

const FILES: &str = "SELECT n.id FROM nodes n
    WHERE n.id = ANY($2) AND n.parent_id IS NOT NULL AND n.trashed_at IS NULL
      AND node_is_reachable(n.id)
      AND (n.owner_id = $1 OR share_bits($1, n.id, $3) > 0)";
const CONTACTS: &str = "SELECT o.id FROM dav_objects o JOIN dav_collections c ON c.id = o.collection_id
    JOIN users u ON u.id = c.owner_id
    WHERE o.id = ANY($2)
      AND (c.owner_id = $1 OR (NOT u.is_disabled AND EXISTS (
            SELECT 1 FROM dav_shares s WHERE s.collection_id = c.id
              AND (s.user_id = $1 OR s.group_id IN (SELECT group_id FROM group_members WHERE user_id = $1)))))";
const MAIL: &str = "SELECT m.id FROM mail_messages m WHERE m.id = ANY($2) AND m.user_id = $1
    AND EXISTS (SELECT 1 FROM mail_mailbox_messages mm JOIN mail_mailboxes b ON b.id = mm.mailbox_id
                WHERE mm.message_id = m.id AND NOT mm.is_deleted AND b.user_id = $1
                  AND (b.role IS NULL OR b.role IN ('inbox', 'sent', 'archive')))";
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
            Kind::Contact => sqlx::query_scalar(CONTACTS).bind(user).bind(ids),
            Kind::Person => sqlx::query_scalar(PEOPLE).bind(user).bind(ids),
            Kind::Mail => sqlx::query_scalar(MAIL).bind(user).bind(ids),
            Kind::Plugin => return visible_entries(&self.db, user, ids).await,
        };
        Ok(query.fetch_all(&self.db).await?.into_iter().collect())
    }
}
