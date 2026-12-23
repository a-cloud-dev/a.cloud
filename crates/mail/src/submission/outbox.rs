use acloud_core::mail::{Due, Flags, Posted, Role};
use bytes::Bytes;

use super::envelope::Envelope;
use super::send::{Submission, options};

const BATCH: i64 = 20;
const ATTEMPTS: i32 = 3;
const KEPT_SECONDS: i64 = 30 * 86_400;

impl Submission {
    pub async fn send_due(&self) -> acloud_core::Result<usize> {
        let due = self.cloud.mail.claim_outbox(BATCH).await?;
        let taken = due.len();
        for message in due {
            self.send_one_due(message).await?;
        }
        self.cloud
            .mail
            .forget_outbox(self.now() - KEPT_SECONDS)
            .await?;
        Ok(taken)
    }

    async fn send_one_due(&self, message: Due) -> acloud_core::Result<()> {
        let posted = match self.post(&message).await {
            Ok(posted) => posted,
            Err(reason) if reason == "failed" && message.attempts < ATTEMPTS => return Ok(()),
            Err(reason) => Posted {
                error: reason.to_owned(),
                ..Posted::default()
            },
        };
        if posted.error.is_empty() {
            self.file_sent(&message).await;
        }
        self.cloud.mail.finish_outbox(message.id, &posted).await
    }

    async fn post(&self, message: &Due) -> Result<Posted, &'static str> {
        let owns = self.owns(message.user_id, &message.envelope_from).await;
        if !owns.map_err(|_| "failed")? {
            return Err("not-your-address");
        }
        if message.attempts == 1
            && !self
                .within_limits(message.user_id, message.recipients.len())
                .await
        {
            return Err("throttled");
        }
        let recipients: Vec<&str> = message.recipients.iter().map(String::as_str).collect();
        let envelope = Envelope {
            from: &message.envelope_from,
            message_id: &message.message_id,
            recipients: &recipients,
            outbox: Some(message.id),
        };
        let routed = self
            .route(message.user_id, &envelope, &message.delivered)
            .await
            .map_err(|_| "failed")?;
        Ok(Posted {
            error: String::new(),
            refused: routed.refused,
            queue_id: routed.queue_id,
        })
    }

    async fn file_sent(&self, message: &Due) {
        let filed = async {
            let sent = self.mailbox(message.user_id, Role::Sent).await.ok();
            if let Some(sent) = sent {
                let raw = Bytes::from(message.stored.clone());
                let key = format!("outbox:{}", message.id);
                self.cloud
                    .mail
                    .append_once(message.user_id, sent, raw, (options(Flags::seen()), &key))
                    .await?;
            }
            if let Some(draft) = message.draft_message {
                self.cloud.mail.drop_draft(message.user_id, draft).await?;
            }
            Ok::<_, acloud_core::Error>(())
        };
        if let Err(error) = filed.await {
            tracing::warn!(%error, outbox = message.id, "a sent message could not be filed");
        }
    }
}
