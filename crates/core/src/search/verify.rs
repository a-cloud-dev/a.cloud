use std::collections::HashSet;

use super::{Kind, Search};
use crate::Result;
use crate::capabilities::visible_entries;
use crate::secret::unix_now;

const FILES: &str = "SELECT n.id FROM nodes n
    WHERE n.id = ANY($2) AND n.parent_id IS NOT NULL AND n.trashed_at IS NULL
      AND node_is_reachable(n.id)
      AND (n.owner_id = $1 OR share_bits($1, n.id, $3) > 0)";
const WIKI: &str = "SELECT p.id FROM wiki_pages p JOIN wiki_spaces s ON s.id = p.space_id
    WHERE p.id = ANY($2) AND p.state = 'current' AND s.state = 'current'
      AND p.published_version IS NOT NULL AND wiki_page_role(p.id, $1) > 0";
const ISSUES: &str =
    "SELECT i.id FROM issues i WHERE i.id = ANY($2) AND project_role($1, i.project_id) > 0";
const EVENTS: &str = "SELECT o.id FROM dav_objects o JOIN dav_collections c ON c.id = o.collection_id
    JOIN users u ON u.id = c.owner_id
    WHERE o.id = ANY($2) AND o.component = $3
      AND (c.owner_id = $1 OR (NOT u.is_disabled AND o.class = 'PUBLIC' AND EXISTS (
            SELECT 1 FROM dav_shares s WHERE s.collection_id = c.id
              AND s.role IN ('view', 'edit', 'manage')
              AND (s.user_id = $1 OR s.group_id IN (SELECT group_id FROM group_members WHERE user_id = $1)))))";
const MAIL: &str = "SELECT m.id FROM mail_messages m WHERE m.id = ANY($2) AND m.user_id = $1
    AND EXISTS (SELECT 1 FROM mail_mailbox_messages mm JOIN mail_mailboxes b ON b.id = mm.mailbox_id
                WHERE mm.message_id = m.id AND NOT mm.is_deleted AND b.user_id = $1
                  AND (b.role IS NULL OR b.role IN ('inbox', 'sent', 'archive')))";
const CHAT: &str = "SELECT DISTINCT e.stream_pos FROM chat_events e
    JOIN chat_memberships m ON m.room_id = e.room_id AND m.user_id = $1 AND m.membership = 'join'
    JOIN chat_visibility_spans s ON s.room_id = e.room_id AND s.user_id = $1
         AND e.stream_pos >= s.from_pos AND (s.to_pos IS NULL OR e.stream_pos <= s.to_pos)
    WHERE e.stream_pos = ANY($2) AND e.event_type = 'm.room.message' AND e.redacted_by IS NULL
      AND NOT EXISTS (SELECT 1 FROM chat_current_state c WHERE c.room_id = e.room_id
                      AND c.event_type = 'm.room.encryption')";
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
            Kind::Wiki => sqlx::query_scalar(WIKI).bind(user).bind(ids),
            Kind::Issue => sqlx::query_scalar(ISSUES).bind(user).bind(ids),
            Kind::Event => sqlx::query_scalar(EVENTS)
                .bind(user)
                .bind(ids)
                .bind("VEVENT"),
            Kind::Contact => sqlx::query_scalar(EVENTS)
                .bind(user)
                .bind(ids)
                .bind("VCARD"),
            Kind::Person => sqlx::query_scalar(PEOPLE).bind(user).bind(ids),
            Kind::Mail => sqlx::query_scalar(MAIL).bind(user).bind(ids),
            Kind::Chat => sqlx::query_scalar(CHAT).bind(user).bind(ids),
            Kind::Plugin => return visible_entries(&self.db, user, ids).await,
        };
        Ok(query.fetch_all(&self.db).await?.into_iter().collect())
    }
}
