use bytes::Bytes;
use futures_util::stream;
use sqlx::PgConnection;

use super::Mail;
use super::deliver::MAX_MESSAGE_BYTES;
use super::flags::Flags;
use super::lock::{Locked, allocate_uids, lock_one, user_turn};
use super::notify::notify;
use super::summary::{Summary, summarize};
use super::threads::assign_thread;
use crate::blobs::StoredBlob;
use crate::files::Usage;
use crate::secret::unix_now;
use crate::{Error, Result};

#[derive(Clone, Debug, Default)]
pub struct AppendOptions {
    pub flags: Flags,
    pub internal_date: Option<i64>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Appended {
    pub mailbox_id: i64,
    pub uid: i64,
    pub uidvalidity: i64,
    pub modseq: i64,
    pub message_id: i64,
    pub thread_id: i64,
    pub blob: String,
    pub size: i64,
}

pub(crate) struct Prepared {
    pub blob: StoredBlob,
    pub summary: Summary,
    pub received_at: i64,
}

pub(crate) struct Placement<'a> {
    pub user_id: i64,
    pub mailbox: Locked,
    pub flags: &'a Flags,
    pub internal_date: i64,
    pub delivery_key: Option<&'a str>,
}

async fn sync_directories(path: &std::path::Path) -> Result<()> {
    let mut current = path.parent();
    for _ in 0..3 {
        let Some(directory) = current else { break };
        tokio::fs::File::open(directory).await?.sync_all().await?;
        current = directory.parent();
    }
    Ok(())
}

fn require_size(raw: &Bytes) -> Result<()> {
    if i64::try_from(raw.len()).unwrap_or(i64::MAX) > MAX_MESSAGE_BYTES {
        return Err(Error::invalid("message", "the message is too large"));
    }
    Ok(())
}

impl Mail {
    pub(crate) async fn store_raw(&self, raw: &Bytes) -> Result<StoredBlob> {
        require_size(raw)?;
        let blobs = self.files.blobs();
        let chunks = stream::iter([Ok::<_, std::io::Error>(raw.clone())]);
        let blob = blobs.store(chunks, Some(MAX_MESSAGE_BYTES)).await?;
        sync_directories(&blobs.path(&blob.hash)?).await?;
        Ok(blob)
    }

    pub(crate) async fn prepare(&self, raw: &Bytes) -> Result<Prepared> {
        require_size(raw)?;
        let received_at = unix_now();
        let parse_input = raw.clone();
        let summary = tokio::task::spawn_blocking(move || summarize(&parse_input, received_at))
            .await
            .map_err(|_| Error::WorkerStopped)?;
        let blob = self.store_raw(raw).await?;
        Ok(Prepared {
            blob,
            summary,
            received_at,
        })
    }

    pub(crate) async fn files_usage(&self, user_id: i64) -> Result<Usage> {
        self.files.usage(user_id).await
    }
}

pub(crate) async fn check_quota(
    conn: &mut PgConnection,
    files: Usage,
    user_id: i64,
    extra: i64,
) -> Result<()> {
    let Some(quota) = files.quota else {
        return Ok(());
    };
    let mail: i64 = sqlx::query_scalar(
        "SELECT COALESCE(sum(size), 0)::bigint FROM mail_messages WHERE user_id = $1",
    )
    .bind(user_id)
    .fetch_one(conn)
    .await?;
    let committed = files
        .used
        .saturating_add(files.trashed)
        .saturating_add(mail)
        .saturating_add(extra);
    if committed > quota {
        Err(Error::QuotaExceeded)
    } else {
        Ok(())
    }
}

impl Mail {
    pub async fn append(
        &self,
        user_id: i64,
        mailbox_id: i64,
        raw: Bytes,
        options: AppendOptions,
    ) -> Result<Appended> {
        self.place(user_id, mailbox_id, raw, (options, None))
            .await?
            .ok_or(Error::Changed)
    }

    pub async fn append_once(
        &self,
        user_id: i64,
        mailbox_id: i64,
        raw: Bytes,
        (options, key): (AppendOptions, &str),
    ) -> Result<()> {
        self.place(user_id, mailbox_id, raw, (options, Some(key)))
            .await?;
        Ok(())
    }

    async fn place(
        &self,
        user_id: i64,
        mailbox_id: i64,
        raw: Bytes,
        (options, delivery_key): (AppendOptions, Option<&str>),
    ) -> Result<Option<Appended>> {
        let flags = options.flags.normalized()?;
        let prepared = self.prepare(&raw).await?;
        let usage = self.files_usage(user_id).await?;
        let mut tx = self.db.begin().await?;
        user_turn(&mut tx, user_id).await?;
        let mailbox = lock_one(&mut tx, user_id, mailbox_id).await?;
        check_quota(&mut tx, usage, user_id, prepared.blob.size).await?;
        let internal_date = options.internal_date.unwrap_or(prepared.received_at);
        let placement = Placement {
            user_id,
            mailbox,
            flags: &flags,
            internal_date,
            delivery_key,
        };
        let appended = insert_and_place(&mut tx, &placement, &prepared).await?;
        if appended.is_some() {
            tx.commit().await?;
        }
        Ok(appended)
    }
}

async fn insert_row(
    conn: &mut PgConnection,
    placement: &Placement<'_>,
    prepared: &Prepared,
    thread_id: i64,
) -> Result<Option<i64>> {
    let summary = &prepared.summary;
    Ok(sqlx::query_scalar(
        "INSERT INTO mail_messages (user_id, blob, size, internal_date, received_at, sent_at, thread_id, \
           rfc_message_id, in_reply_to, reference_ids, subject, thread_subject, from_text, to_text, cc_text, \
           from_address, has_attachment, preview, delivery_key) \
         VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16,$17,$18,$19) \
         ON CONFLICT DO NOTHING RETURNING id",
    )
    .bind(placement.user_id)
    .bind(&prepared.blob.hash)
    .bind(prepared.blob.size)
    .bind(placement.internal_date)
    .bind(prepared.received_at)
    .bind(summary.sent_at)
    .bind(thread_id)
    .bind(&summary.rfc_message_id)
    .bind(&summary.in_reply_to)
    .bind(&summary.reference_ids)
    .bind(&summary.subject)
    .bind(&summary.thread_subject)
    .bind(&summary.from_text)
    .bind(&summary.to_text)
    .bind(&summary.cc_text)
    .bind(&summary.from_address)
    .bind(summary.has_attachment)
    .bind(&summary.preview)
    .bind(placement.delivery_key)
    .fetch_optional(conn)
    .await?)
}

pub(crate) async fn insert_and_place(
    conn: &mut PgConnection,
    placement: &Placement<'_>,
    prepared: &Prepared,
) -> Result<Option<Appended>> {
    let thread_id = assign_thread(
        conn,
        placement.user_id,
        &prepared.summary,
        prepared.received_at,
    )
    .await?;
    let Some(message_id) = insert_row(conn, placement, prepared, thread_id).await? else {
        return Ok(None);
    };
    let (uid, modseq) = allocate_uids(conn, &placement.mailbox, 1).await?;
    let flags = placement.flags;
    sqlx::query(
        "INSERT INTO mail_mailbox_messages (mailbox_id, uid, message_id, modseq, created_modseq, \
           is_seen, is_answered, is_flagged, is_deleted, is_draft, keywords) \
         VALUES ($1, $2, $3, $4, $4, $5, $6, $7, $8, $9, $10)",
    )
    .bind(placement.mailbox.id)
    .bind(uid)
    .bind(message_id)
    .bind(modseq)
    .bind(flags.seen)
    .bind(flags.answered)
    .bind(flags.flagged)
    .bind(flags.deleted)
    .bind(flags.draft)
    .bind(&flags.keywords)
    .execute(&mut *conn)
    .await?;
    notify(conn, placement.user_id, placement.mailbox.id, modseq).await?;
    Ok(Some(Appended {
        mailbox_id: placement.mailbox.id,
        uid,
        uidvalidity: placement.mailbox.uidvalidity,
        modseq,
        message_id,
        thread_id,
        blob: prepared.blob.hash.clone(),
        size: prepared.blob.size,
    }))
}
