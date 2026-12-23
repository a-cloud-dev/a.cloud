use super::{Capabilities, CapabilityResult, Invocation, number};

const COUNTER: &str = "SELECT seq, mailboxes_seq FROM mail_change_counters WHERE user_id = $1";
const CHANGED: &str = "SELECT thread_id, mailbox_id, messages = 0, seq FROM mail_heads
    WHERE user_id = $1 AND (seq, mailbox_id, thread_id) > ($2, $3, $4)
    ORDER BY seq, mailbox_id, thread_id LIMIT $5";
const MAX_CHANGES: u32 = 500;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThreadChange {
    pub thread: i64,
    pub mailbox: i64,
    pub gone: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MailChanges {
    pub token: String,
    pub threads: Vec<ThreadChange>,
    pub mailboxes: bool,
    pub more: bool,
}

impl Capabilities {
    pub async fn mail_changes(
        &self,
        invocation: &Invocation,
        since: Option<&str>,
        limit: u32,
    ) -> CapabilityResult<MailChanges> {
        let (user, _) = self.owner(invocation).await?;
        let (now, mailboxes_at): (i64, i64) = sqlx::query_as(COUNTER)
            .bind(user)
            .fetch_optional(&self.db)
            .await?
            .unwrap_or_default();
        let Some(since) = since else {
            return Ok(MailChanges {
                token: end_of(now),
                threads: Vec::new(),
                mailboxes: false,
                more: false,
            });
        };
        let (seq, mailbox, thread) = position(since)?;
        let limit = limit.clamp(1, MAX_CHANGES) as usize;
        let mut found: Vec<(i64, i64, bool, i64)> = sqlx::query_as(CHANGED)
            .bind(user)
            .bind(seq)
            .bind(mailbox)
            .bind(thread)
            .bind(i64::try_from(limit + 1).unwrap_or(i64::MAX))
            .fetch_all(&self.db)
            .await?;
        let more = found.len() > limit;
        found.truncate(limit);
        let token = match found.last().filter(|_| more) {
            Some((thread, mailbox, _, seq)) => format!("{seq}.{mailbox}.{thread}"),
            None => end_of(found.last().map_or(now, |last| last.3.max(now))),
        };
        Ok(MailChanges {
            token,
            threads: found
                .into_iter()
                .map(|(thread, mailbox, gone, _)| ThreadChange {
                    thread,
                    mailbox,
                    gone,
                })
                .collect(),
            mailboxes: mailboxes_at > seq,
            more,
        })
    }
}

fn end_of(seq: i64) -> String {
    format!("{seq}.{}.{}", i64::MAX, i64::MAX)
}

fn position(token: &str) -> CapabilityResult<(i64, i64, i64)> {
    let mut parts = token.splitn(3, '.');
    let mut next = || number(parts.next().unwrap_or_default());
    Ok((next()?, next()?, next()?))
}
