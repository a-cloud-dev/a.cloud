use super::{Capabilities, CapabilityResult, Invocation, number};

const COUNTS: &str = include_str!("../../../sql/port/mail_counts.sql");
const LABELS: &str = "SELECT DISTINCT k FROM mail_mailboxes b
    JOIN mail_mailbox_messages x ON x.mailbox_id = b.id, unnest(x.keywords) k
    WHERE b.user_id = $1 ORDER BY k LIMIT 200";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MailMailbox {
    pub id: String,
    pub name: String,
    pub purpose: String,
    pub total: u64,
    pub unread: u64,
}

fn shown((id, name, role, total, unread): (i64, String, Option<String>, i64, i64)) -> MailMailbox {
    MailMailbox {
        id: id.to_string(),
        name,
        purpose: role.unwrap_or_else(|| "other".to_owned()),
        total: u64::try_from(total).unwrap_or_default(),
        unread: u64::try_from(unread).unwrap_or_default(),
    }
}

impl Capabilities {
    pub async fn mail_mailboxes(
        &self,
        invocation: &Invocation,
    ) -> CapabilityResult<Vec<MailMailbox>> {
        let (user, mail) = self.owner(invocation).await?;
        mail.mailboxes(user).await?;
        let found: Vec<(i64, String, Option<String>, i64, i64)> = sqlx::query_as(COUNTS)
            .bind(user)
            .fetch_all(&self.db)
            .await?;
        Ok(found.into_iter().map(shown).collect())
    }

    pub async fn create_mail_mailbox(
        &self,
        invocation: &Invocation,
        name: &str,
    ) -> CapabilityResult<MailMailbox> {
        let (user, mail) = self.owner(invocation).await?;
        let made = mail.create_mailbox(user, name).await?;
        Ok(shown((made.id, made.name, made.role, 0, 0)))
    }

    pub async fn rename_mail_mailbox(
        &self,
        invocation: &Invocation,
        id: &str,
        name: &str,
    ) -> CapabilityResult<()> {
        let (user, mail) = self.owner(invocation).await?;
        mail.rename_mailbox(user, number(id)?, name).await?;
        Ok(())
    }

    pub async fn delete_mail_mailbox(
        &self,
        invocation: &Invocation,
        id: &str,
    ) -> CapabilityResult<()> {
        let (user, mail) = self.owner(invocation).await?;
        mail.delete_mailbox(user, number(id)?).await?;
        Ok(())
    }

    pub async fn mail_labels(&self, invocation: &Invocation) -> CapabilityResult<Vec<String>> {
        let (user, _) = self.owner(invocation).await?;
        Ok(sqlx::query_scalar(LABELS)
            .bind(user)
            .fetch_all(&self.db)
            .await?)
    }
}
