use std::sync::Arc;

use mail_parser::MessageParser;
use tokio::sync::OnceCell;

use super::content::{attached, part_of};
use super::display::{MailAddresses, drawn};
use super::picture_cache::{self, Extracted};
use super::{Capabilities, CapabilityError, CapabilityResult, Invocation, MailDisplay, number};
use crate::secret::unix_now;

const SENDER: &str = "SELECT lower(from_address) FROM mail_messages WHERE user_id = $1 AND id = $2";
const ALLOWED: &str = "SELECT EXISTS (SELECT 1 FROM mail_picture_consents
        WHERE user_id = $1 AND scope = 'message' AND subject = $2::TEXT)
    OR (EXISTS (SELECT 1 FROM mail_picture_consents
            WHERE user_id = $1 AND scope = 'sender' AND subject = $3)
        AND NOT EXISTS (SELECT 1 FROM mail_mailbox_messages p
            JOIN mail_mailboxes b ON b.id = p.mailbox_id
            WHERE p.message_id = $2 AND b.role = 'junk'))";
const ALLOW: &str = "INSERT INTO mail_picture_consents (user_id, scope, subject, created_at)
    VALUES ($1, $2, $3, $4) ON CONFLICT DO NOTHING";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MailView {
    pub display: MailDisplay,
    pub sender: String,
    pub shows_pictures: bool,
}

impl Capabilities {
    async fn consent(&self, user: i64, message: i64) -> CapabilityResult<(String, bool)> {
        let sender: String = sqlx::query_scalar(SENDER)
            .bind(user)
            .bind(message)
            .fetch_optional(&self.db)
            .await?
            .ok_or(CapabilityError::NotFound)?;
        let allowed: bool = sqlx::query_scalar(ALLOWED)
            .bind(user)
            .bind(message)
            .bind(&sender)
            .fetch_one(&self.db)
            .await?;
        Ok((sender, allowed))
    }

    pub async fn mail_view(
        &self,
        invocation: &Invocation,
        message: &str,
        base: &str,
    ) -> CapabilityResult<MailView> {
        let (user, _) = self.owner(invocation).await?;
        let (sender, shows_pictures) = self.consent(user, number(message)?).await?;
        let addresses = MailAddresses {
            base,
            show_remote: shows_pictures,
        };
        let display = self
            .mail_display(invocation, message, Some(addresses))
            .await?;
        Ok(MailView {
            display,
            sender,
            shows_pictures,
        })
    }

    pub async fn allow_mail_pictures(
        &self,
        invocation: &Invocation,
        message: &str,
        for_sender: bool,
    ) -> CapabilityResult<()> {
        let (user, _) = self.owner(invocation).await?;
        let id = number(message)?;
        let (sender, _) = self.consent(user, id).await?;
        let (scope, subject) = if for_sender && !sender.is_empty() {
            ("sender", sender)
        } else {
            ("message", id.to_string())
        };
        sqlx::query(ALLOW)
            .bind(user)
            .bind(scope)
            .bind(subject)
            .bind(unix_now())
            .execute(&self.db)
            .await?;
        Ok(())
    }

    pub async fn mail_remote_picture(
        &self,
        invocation: &Invocation,
        message: &str,
        index: usize,
    ) -> CapabilityResult<String> {
        let (user, _) = self.owner(invocation).await?;
        let (_, allowed) = self.consent(user, number(message)?).await?;
        if !allowed {
            return Err(CapabilityError::Denied);
        }
        let slot = self.extracted(user, message).await?;
        let found = slot.get().and_then(|found| found.remote.get(index));
        found.cloned().ok_or(CapabilityError::NotFound)
    }

    pub async fn mail_inline_picture(
        &self,
        invocation: &Invocation,
        message: &str,
        index: usize,
    ) -> CapabilityResult<Vec<u8>> {
        let (user, _) = self.owner(invocation).await?;
        let slot = self.extracted(user, message).await?;
        let found = slot.get().and_then(|found| found.inline.get(&index));
        found.cloned().ok_or(CapabilityError::NotFound)
    }

    async fn extracted(
        &self,
        user: i64,
        message: &str,
    ) -> CapabilityResult<Arc<OnceCell<Extracted>>> {
        let (content, _) = self.message_blob(user, message).await?;
        let slot = picture_cache::slot(&content);
        slot.get_or_try_init(|| async {
            let raw = self.whole_blob(&content).await?;
            tokio::task::spawn_blocking(move || extract(&raw))
                .await
                .map_err(|_| CapabilityError::Unavailable)
        })
        .await?;
        Ok(slot)
    }
}

fn extract(raw: &[u8]) -> Extracted {
    let (_, remote, _) = drawn(raw, None);
    let parsed = MessageParser::default().parse(raw);
    let parts = parsed.as_ref().map(attached).unwrap_or_default();
    let inline = parts
        .iter()
        .enumerate()
        .filter(|(index, part)| part_of(*index, part).content_id.is_some())
        .map(|(index, part)| (index, part.decoded().into_owned()))
        .collect();
    Extracted { remote, inline }
}
