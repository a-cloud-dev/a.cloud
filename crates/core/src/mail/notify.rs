use std::time::Duration;

use sqlx::{PgConnection, PgPool};

use super::NOTIFY_CHANNEL;
use crate::Result;
use crate::events::NodeListener;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MailChange {
    pub user_id: i64,
    pub mailbox_id: i64,
    pub modseq: i64,
}

impl MailChange {
    fn parse(payload: &str) -> Option<Self> {
        let mut parts = payload.split(':');
        let change = Self {
            user_id: parts.next()?.parse().ok()?,
            mailbox_id: parts.next()?.parse().ok()?,
            modseq: parts.next()?.parse().ok()?,
        };
        parts.next().is_none().then_some(change)
    }
}

pub(crate) async fn notify(
    conn: &mut PgConnection,
    user_id: i64,
    mailbox_id: i64,
    modseq: i64,
) -> Result<()> {
    sqlx::query("SELECT pg_notify($1, $2)::text")
        .bind(NOTIFY_CHANNEL)
        .bind(format!("{user_id}:{mailbox_id}:{modseq}"))
        .fetch_one(conn)
        .await?;
    Ok(())
}

pub struct MailListener {
    inner: NodeListener,
}

impl MailListener {
    pub async fn connect(db: &PgPool) -> Result<Self> {
        let inner = NodeListener::connect(db, &[NOTIFY_CHANNEL]).await?;
        Ok(Self { inner })
    }

    pub async fn recv(&mut self) -> Result<MailChange> {
        loop {
            let notification = self.inner.recv().await?;
            if let Some(change) = MailChange::parse(notification.payload()) {
                return Ok(change);
            }
        }
    }

    pub async fn recv_within(&mut self, wait: Duration) -> Result<Option<MailChange>> {
        match tokio::time::timeout(wait, self.recv()).await {
            Ok(change) => change.map(Some),
            Err(_) => Ok(None),
        }
    }
}
