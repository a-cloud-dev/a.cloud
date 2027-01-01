use super::{Home, Reader};
use crate::Result;
use acloud_files::{Usage, usage};

const MAX_ITEMS: usize = 6;
const NEW_SHARE_SECONDS: i64 = 14 * 86_400;
const STORAGE_PERCENT: i64 = 90;
const NOTICE_LOOKUP: i64 = 20;

const NEW_SHARES: &str = "SELECT s.id, s.node_id, n.name, n.is_dir, u.display_name, s.created_at
     FROM shares s
     JOIN nodes n ON n.id = s.node_id
     JOIN users u ON u.id = coalesce(
         (SELECT h.id FROM users h WHERE h.id = s.handed_by), s.sharer_id)
     WHERE (s.user_id = $1 OR s.group_id IN (SELECT group_id FROM group_members WHERE user_id = $1))
       AND s.created_at > $2 AND u.id <> $1 AND n.trashed_at IS NULL
       AND (s.expires_at IS NULL OR s.expires_at > $3)
       AND share_bits($1, n.id, $3) & 1 = 1
     ORDER BY s.created_at DESC LIMIT 6";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Waiting {
    Notice {
        id: i64,
        kind: String,
        message: String,
        at: i64,
    },
    Shared {
        id: i64,
        file_id: i64,
        name: String,
        by: String,
        at: i64,
        is_dir: bool,
    },
    Storage {
        used_bytes: i64,
        quota_bytes: i64,
    },
}

fn is_nearly_full(usage: &Usage) -> Option<Waiting> {
    let quota = usage.quota.filter(|quota| *quota > 0)?;
    (usage.used.saturating_mul(100) / quota >= STORAGE_PERCENT).then_some(Waiting::Storage {
        used_bytes: usage.used,
        quota_bytes: quota,
    })
}

impl Home {
    async fn used(&self, person: i64) -> Result<Option<Usage>> {
        let mut c = self.base.connection().await?;
        Ok(usage(&mut c, &[person]).await?.remove(&person))
    }

    async fn new_shares(&self, user: i64, now: i64) -> Result<Vec<Waiting>> {
        let rows: Vec<(i64, i64, String, bool, String, i64)> = sqlx::query_as(NEW_SHARES)
            .bind(user)
            .bind(now - NEW_SHARE_SECONDS)
            .bind(now)
            .fetch_all(&self.db)
            .await?;

        Ok(rows
            .into_iter()
            .map(|(id, file_id, name, is_dir, by, at)| Waiting::Shared {
                id,
                file_id,
                name,
                by,
                at,
                is_dir,
            })
            .collect())
    }

    async fn unread_notices(&self, user: i64) -> Result<Vec<Waiting>> {
        Ok(self
            .notices
            .list(user, NOTICE_LOOKUP)
            .await?
            .into_iter()
            .filter(|notice| notice.read_at.is_none())
            .map(|notice| Waiting::Notice {
                id: notice.id,
                kind: notice.kind,
                message: notice.message,
                at: notice.created_at,
            })
            .collect())
    }

    pub(super) async fn waiting(&self, reader: Reader, now: i64) -> Result<Vec<Waiting>> {
        let (notices, shares, usage) = tokio::join!(
            self.unread_notices(reader.id),
            self.new_shares(reader.id, now),
            self.used(reader.id),
        );
        let mut all = notices.unwrap_or_default();
        all.extend(shares.unwrap_or_default());
        all.extend(usage.ok().flatten().as_ref().and_then(is_nearly_full));
        all.truncate(MAX_ITEMS);

        Ok(all)
    }
}
