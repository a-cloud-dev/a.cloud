use super::locator::document;
use super::{Kind, Search};
use crate::Result;
use crate::secret::unix_now;

const GRANTED: &str = "
SELECT (1::bigint << 56) | $1
UNION ALL
SELECT (2::bigint << 56) | s.node_id FROM shares s
 WHERE (s.user_id = $1 OR s.group_id IN (SELECT group_id FROM group_members WHERE user_id = $1))
   AND (s.expires_at IS NULL OR s.expires_at > $2)
UNION ALL
SELECT (3::bigint << 56) | sp.id FROM wiki_spaces sp WHERE wiki_space_role(sp.id, $1) > 0
UNION ALL
SELECT (7::bigint << 56) | (2::bigint << 48) | d.ref_id FROM search_doc d
 WHERE d.kind = 2 AND (d.locators[1] >> 56) = 7 AND wiki_page_role(d.ref_id, $1) > 0
UNION ALL
SELECT (4::bigint << 56) | visible_projects($1)
UNION ALL
SELECT (5::bigint << 56) | c.id FROM dav_collections c WHERE c.owner_id = $1
UNION ALL
SELECT (5::bigint << 56) | s.collection_id FROM dav_shares s
 WHERE s.role IN ('view', 'edit', 'manage')
   AND (s.user_id = $1 OR s.group_id IN (SELECT group_id FROM group_members WHERE user_id = $1))
UNION ALL
SELECT (8::bigint << 56) | $1
UNION ALL
SELECT (9::bigint << 56) | $1
UNION ALL
SELECT (10::bigint << 56) | search_room_key(m.room_id) FROM chat_memberships m
 WHERE m.user_id = $1 AND m.membership = 'join'
UNION ALL
SELECT (6::bigint << 56)";

impl Search {
    pub async fn granted(&self, user: i64) -> Result<Vec<i64>> {
        let mut locators: Vec<i64> = sqlx::query_scalar(GRANTED)
            .bind(user)
            .bind(unix_now())
            .fetch_all(&self.db)
            .await?;
        let entries = crate::capabilities::readable_entries(&self.db, user).await?;
        locators.extend(entries.into_iter().map(|id| document(Kind::Plugin, id)));
        locators.sort_unstable();
        locators.dedup();
        Ok(locators)
    }
}
