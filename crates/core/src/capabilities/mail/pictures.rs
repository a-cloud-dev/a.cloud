use mail_parser::MessageParser;

use super::content::{attached, part_of};
use super::display::{MailAddresses, drawn};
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
        let (raw, _) = self.raw_message(user, message).await?;
        let (_, mut remote, _) = tokio::task::spawn_blocking(move || drawn(&raw, None))
            .await
            .map_err(|_| CapabilityError::Unavailable)?;
        (index < remote.len())
            .then(|| remote.swap_remove(index))
            .ok_or(CapabilityError::NotFound)
    }

    pub async fn mail_inline_picture(
        &self,
        invocation: &Invocation,
        message: &str,
        index: usize,
    ) -> CapabilityResult<Vec<u8>> {
        let (user, _) = self.owner(invocation).await?;
        let (raw, _) = self.raw_message(user, message).await?;
        let parsed = MessageParser::default()
            .parse(&raw)
            .ok_or(CapabilityError::NotFound)?;
        let parts = attached(&parsed);
        let part = parts.get(index).ok_or(CapabilityError::NotFound)?;
        if part_of(index, part).content_id.is_none() {
            return Err(CapabilityError::NotFound);
        }
        Ok(part.decoded().into_owned())
    }
}
