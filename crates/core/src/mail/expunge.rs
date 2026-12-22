use sqlx::PgConnection;

use super::Mail;
use super::lock::{lock_one, next_modseq};
use super::notify::notify;
use crate::Result;
use crate::secret::unix_now;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Expunged {
    pub modseq: i64,
    pub uids: Vec<i64>,
}

pub(crate) async fn collect_orphans(conn: &mut PgConnection, message_ids: &[i64]) -> Result<()> {
    if message_ids.is_empty() {
        return Ok(());
    }
    let threads: Vec<i64> = sqlx::query_scalar(
        "DELETE FROM mail_messages WHERE id IN (SELECT m.id FROM mail_messages m WHERE m.id = ANY($1) \
           AND NOT EXISTS (SELECT 1 FROM mail_mailbox_messages x WHERE x.message_id = m.id) \
           FOR UPDATE SKIP LOCKED) RETURNING thread_id",
    )
    .bind(message_ids)
    .fetch_all(&mut *conn)
    .await?;
    sqlx::query(
        "DELETE FROM mail_threads t WHERE t.id = ANY($1) \
           AND NOT EXISTS (SELECT 1 FROM mail_messages m WHERE m.thread_id = t.id)",
    )
    .bind(&threads)
    .execute(conn)
    .await?;
    Ok(())
}

pub(crate) async fn remove_rows(
    conn: &mut PgConnection,
    user_id: i64,
    mailbox_id: i64,
    uids: &[i64],
    only_deleted: bool,
) -> Result<Expunged> {
    lock_one(conn, user_id, mailbox_id).await?;
    let removed: Vec<(i64, i64)> = sqlx::query_as(
        "DELETE FROM mail_mailbox_messages WHERE mailbox_id = $1 AND uid = ANY($2) \
         AND ($3 OR is_deleted) RETURNING uid, message_id",
    )
    .bind(mailbox_id)
    .bind(uids)
    .bind(!only_deleted)
    .fetch_all(&mut *conn)
    .await?;
    if removed.is_empty() {
        let modseq = sqlx::query_scalar("SELECT highestmodseq FROM mail_mailboxes WHERE id = $1")
            .bind(mailbox_id)
            .fetch_one(conn)
            .await?;
        return Ok(Expunged {
            modseq,
            uids: Vec::new(),
        });
    }
    let modseq = next_modseq(conn, mailbox_id).await?;
    let gone: Vec<i64> = removed.iter().map(|(uid, _)| *uid).collect();
    sqlx::query(
        "INSERT INTO mail_expunged (mailbox_id, uid, modseq, expunged_at) \
         SELECT $1, u, $3, $4 FROM unnest($2::bigint[]) u",
    )
    .bind(mailbox_id)
    .bind(&gone)
    .bind(modseq)
    .bind(unix_now())
    .execute(&mut *conn)
    .await?;
    let messages: Vec<i64> = removed.iter().map(|(_, message)| *message).collect();
    collect_orphans(conn, &messages).await?;
    notify(conn, user_id, mailbox_id, modseq).await?;
    let mut uids = gone;
    uids.sort_unstable();
    Ok(Expunged { modseq, uids })
}

impl Mail {
    pub async fn expunge(
        &self,
        user_id: i64,
        mailbox_id: i64,
        only: Option<&[i64]>,
    ) -> Result<Expunged> {
        let candidates: Vec<i64> = match only {
            Some(uids) => uids.to_vec(),
            None => self.deleted_uids(user_id, mailbox_id).await?,
        };
        let mut tx = self.db.begin().await?;
        let outcome = remove_rows(&mut tx, user_id, mailbox_id, &candidates, true).await?;
        tx.commit().await?;
        Ok(outcome)
    }

    pub async fn remove_messages(
        &self,
        user_id: i64,
        mailbox_id: i64,
        uids: &[i64],
    ) -> Result<Expunged> {
        let mut tx = self.db.begin().await?;
        let outcome = remove_rows(&mut tx, user_id, mailbox_id, uids, false).await?;
        tx.commit().await?;
        Ok(outcome)
    }

    async fn deleted_uids(&self, user_id: i64, mailbox_id: i64) -> Result<Vec<i64>> {
        self.require_mailbox(user_id, mailbox_id).await?;
        Ok(sqlx::query_scalar(
            "SELECT uid FROM mail_mailbox_messages WHERE mailbox_id = $1 AND is_deleted ORDER BY uid",
        )
        .bind(mailbox_id)
        .fetch_all(&self.db)
        .await?)
    }

    pub async fn purge_orphans(&self) -> Result<u64> {
        let removed = crate::batches::drain(|| self.purge_orphan_messages()).await?;
        crate::batches::drain(|| self.purge_empty_threads()).await?;
        Ok(removed)
    }

    async fn purge_orphan_messages(&self) -> Result<u64> {
        let removed = sqlx::query(
            "DELETE FROM mail_messages WHERE id IN (SELECT m.id FROM mail_messages m \
               WHERE NOT EXISTS (SELECT 1 FROM mail_mailbox_messages x WHERE x.message_id = m.id) \
               FOR UPDATE SKIP LOCKED LIMIT $1)",
        )
        .bind(crate::batches::BATCH)
        .execute(&self.db)
        .await?;
        Ok(removed.rows_affected())
    }

    async fn purge_empty_threads(&self) -> Result<u64> {
        let removed = sqlx::query(
            "DELETE FROM mail_threads WHERE id IN (SELECT t.id FROM mail_threads t \
               WHERE NOT EXISTS (SELECT 1 FROM mail_messages m WHERE m.thread_id = t.id) \
               FOR UPDATE SKIP LOCKED LIMIT $1)",
        )
        .bind(crate::batches::BATCH)
        .execute(&self.db)
        .await?;
        Ok(removed.rows_affected())
    }
}
