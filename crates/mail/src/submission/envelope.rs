use acloud_core::mail::{DeliveryOptions, NewQueued, RecipientOutcome, Role};
use bytes::Bytes;

use super::send::{SendError, Submission};
use crate::outbound::dkim::{self, Signing};

pub(super) struct Envelope<'a> {
    pub from: &'a str,
    pub message_id: &'a str,
    pub recipients: &'a [&'a str],
    pub outbox: Option<i64>,
}

#[derive(Default)]
pub(super) struct Routed {
    pub refused: Vec<String>,
    pub queue_id: Option<i64>,
}

impl Submission {
    pub(super) async fn route(
        &self,
        user_id: i64,
        envelope: &Envelope<'_>,
        raw: &[u8],
    ) -> Result<Routed, SendError> {
        let mut locals: Vec<(i64, &str)> = Vec::new();
        let mut remotes: Vec<String> = Vec::new();
        for address in envelope.recipients {
            match self.cloud.mail.resolve_recipient(address).await {
                Ok(Some(user)) => locals.push((user, address)),
                Ok(None) => remotes.push((*address).to_owned()),
                Err(_) => return Err(SendError::Failed),
            }
        }
        let mut routed = Routed::default();
        if !locals.is_empty() {
            routed.refused = self.deliver_local(user_id, envelope, &locals, raw).await?;
        }
        if !remotes.is_empty() {
            routed.queue_id = Some(self.enqueue(user_id, envelope, remotes, raw).await?);
        }
        Ok(routed)
    }

    async fn deliver_local(
        &self,
        user_id: i64,
        envelope: &Envelope<'_>,
        locals: &[(i64, &str)],
        raw: &[u8],
    ) -> Result<Vec<String>, SendError> {
        let mut users: Vec<i64> = locals.iter().map(|(user, _)| *user).collect();
        users.sort_unstable();
        users.dedup();
        let mut stored = format!("Return-Path: <{}>\r\n", envelope.from).into_bytes();
        stored.extend_from_slice(raw);
        let options = DeliveryOptions {
            key: Some(format!("web:{user_id}:{}", envelope.message_id)),
            role: Some(Role::Inbox),
            ..DeliveryOptions::default()
        };
        let report = self
            .cloud
            .mail
            .deliver_with(&users, Bytes::from(stored), &options)
            .await
            .map_err(|_| SendError::Failed)?;
        let mut failed = Vec::new();
        for (user, outcome) in &report.recipients {
            if matches!(
                outcome,
                RecipientOutcome::Rejected
                    | RecipientOutcome::QuotaExceeded
                    | RecipientOutcome::Temporary
            ) {
                failed.extend(
                    locals
                        .iter()
                        .filter(|(id, _)| id == user)
                        .map(|(_, address)| (*address).to_owned()),
                );
            }
        }
        Ok(failed)
    }

    async fn enqueue(
        &self,
        user_id: i64,
        envelope: &Envelope<'_>,
        remotes: Vec<String>,
        raw: &[u8],
    ) -> Result<i64, SendError> {
        let domain = envelope
            .from
            .rsplit_once('@')
            .map(|(_, domain)| domain.to_owned())
            .unwrap_or_default();
        let signed = match dkim::sign(&self.cloud, &self.keys, &domain, raw).await {
            Signing::Signed(signed) => signed,
            Signing::NoKey | Signing::Failed(_) => raw.to_vec(),
        };
        self.cloud
            .mail
            .enqueue_once(
                envelope.outbox,
                NewQueued {
                    user_id: Some(user_id),
                    envelope_from: envelope.from.to_owned(),
                    recipients: remotes,
                    raw: Bytes::from(signed),
                    dsn_needed: true,
                },
            )
            .await
            .map_err(|_| SendError::Failed)
    }
}
