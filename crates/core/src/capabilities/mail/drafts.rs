use bytes::Bytes;

use super::compose::{Letter, Loaded, checked, new_message_id};
use super::content::{attached, part_of};
use super::quoting::quoted;
use super::written::html_of_document;
use super::{
    Capabilities, CapabilityError, CapabilityResult, Invocation, MailAddressee, canonical, number,
};
use crate::capabilities::CallBlobs;
use crate::mail::{AppendOptions, Flags, Mail, Role};
use crate::secret::unix_now;

const CLAIM: &str = "INSERT INTO mail_draft_keys (user_id, key, message_id, created_at)
    VALUES ($1, $2, 0, $3) ON CONFLICT DO NOTHING";
const CLAIMED: &str = "SELECT message_id FROM mail_draft_keys WHERE user_id = $1 AND key = $2";
const SETTLE: &str = "UPDATE mail_draft_keys SET message_id = $3 WHERE user_id = $1 AND key = $2";
const FORGET: &str = "DELETE FROM mail_draft_keys WHERE user_id = $1 AND key = $2";
const EXPIRE: &str = "DELETE FROM mail_draft_keys WHERE user_id = $1 AND created_at < $2";
const PARENT: &str = "SELECT rfc_message_id, reference_ids FROM mail_messages
    WHERE user_id = $1 AND id = $2";

const MAX_ATTACHMENTS: usize = 20;
const MAX_ATTACHED: usize = 20 * 1024 * 1024;
const MAX_KEY: usize = 128;
const KEY_DAYS: i64 = 7 * 86_400;
const MAX_REFERENCES: usize = 20;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MailSource {
    Blob(String),
    Part { message: String, index: u32 },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MailAttachment {
    pub source: MailSource,
    pub content_id: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MailDraft {
    pub identity: String,
    pub to: Vec<MailAddressee>,
    pub cc: Vec<MailAddressee>,
    pub bcc: Vec<MailAddressee>,
    pub subject: String,
    pub text: String,
    pub document: Option<String>,
    pub quotes: Option<String>,
    pub in_reply_to: Option<String>,
    pub attachments: Vec<MailAttachment>,
}

pub(super) fn check_key(key: &str) -> CapabilityResult<()> {
    if key.is_empty() || key.len() > MAX_KEY {
        return Err(CapabilityError::Invalid("a key has 1 to 128 bytes".into()));
    }
    Ok(())
}

impl Capabilities {
    pub(super) async fn own_identity(
        &self,
        user: i64,
        mail: &Mail,
        address: &str,
    ) -> CapabilityResult<MailAddressee> {
        let address = canonical(address)?;
        let owned = mail.addresses_of(user).await?;
        if !owned
            .iter()
            .any(|a| format!("{}@{}", a.local_part, a.domain) == address)
        {
            return Err(CapabilityError::Denied);
        }
        let name: String = sqlx::query_scalar("SELECT display_name FROM users WHERE id = $1")
            .bind(user)
            .fetch_one(&self.db)
            .await?;
        Ok(MailAddressee { name, address })
    }

    async fn loaded(
        &self,
        (invocation, call): (&Invocation, &CallBlobs),
        user: i64,
        wanted: &MailAttachment,
    ) -> CapabilityResult<Loaded> {
        let content_id = wanted.content_id.clone();
        match &wanted.source {
            MailSource::Blob(id) => {
                let found = self.blob(invocation, id, call).await?;
                if found.size > MAX_ATTACHED as u64 {
                    return Err(too_large());
                }
                let data = self.blob_bytes(invocation, id, call).await?;
                Ok(Loaded {
                    name: found.name,
                    media_type: found.media_type,
                    data,
                    content_id,
                })
            }
            MailSource::Part { message, index } => {
                let (raw, _) = self.raw_message(user, message).await?;
                let parsed = mail_parser::MessageParser::default()
                    .parse(&raw)
                    .ok_or(CapabilityError::NotFound)?;
                let parts = attached(&parsed);
                let part = parts
                    .get(*index as usize)
                    .ok_or(CapabilityError::NotFound)?;
                let found = part_of(*index as usize, part);
                Ok(Loaded {
                    name: found.name,
                    media_type: found.media_type,
                    data: part.decoded().into_owned(),
                    content_id,
                })
            }
        }
    }

    pub(super) async fn letter(
        &self,
        (invocation, call): (&Invocation, &CallBlobs),
        user: i64,
        mail: &Mail,
        draft: &MailDraft,
    ) -> CapabilityResult<Letter> {
        let from = self.own_identity(user, mail, &draft.identity).await?;
        if draft.attachments.len() > MAX_ATTACHMENTS {
            return Err(CapabilityError::Limit("at most 20 attachments".into()));
        }
        let mut attachments = Vec::with_capacity(draft.attachments.len());
        let mut size = 0;
        for wanted in &draft.attachments {
            let loaded = self.loaded((invocation, call), user, wanted).await?;
            size += loaded.data.len();
            if size > MAX_ATTACHED {
                return Err(too_large());
            }
            attachments.push(loaded);
        }
        let (parent, references) = match &draft.in_reply_to {
            Some(message) => self.parent(user, message).await?,
            None => (None, Vec::new()),
        };
        let (text, html) = self.body(user, draft).await?;
        Ok(Letter {
            message_id: new_message_id(&from.address),
            date: unix_now(),
            from,
            to: checked(&draft.to)?,
            cc: checked(&draft.cc)?,
            bcc: checked(&draft.bcc)?,
            subject: draft.subject.clone(),
            text,
            html,
            parent,
            references,
            attachments,
        })
    }

    async fn body(
        &self,
        user: i64,
        draft: &MailDraft,
    ) -> CapabilityResult<(String, Option<String>)> {
        let (mut text, mut html) = match &draft.document {
            Some(document) => {
                let html = html_of_document(document)?;
                (mailcraft_html::to_text(&html), Some(html))
            }
            None => (draft.text.clone(), None),
        };
        if let Some(original) = &draft.quotes {
            let (raw, _) = self.raw_message(user, original).await?;
            if let Some(quote) = quoted(&raw) {
                let written = html.unwrap_or_else(|| mailcraft_html::from_text(&text));
                html = Some(written + &quote.html);
                text += &quote.text;
            }
        }
        Ok((text, html))
    }

    async fn parent(
        &self,
        user: i64,
        message: &str,
    ) -> CapabilityResult<(Option<String>, Vec<String>)> {
        let (parent, mut references): (Option<String>, Vec<String>) = sqlx::query_as(PARENT)
            .bind(user)
            .bind(number(message)?)
            .fetch_optional(&self.db)
            .await?
            .ok_or(CapabilityError::NotFound)?;
        references.extend(parent.clone());
        let skip = references.len().saturating_sub(MAX_REFERENCES);
        Ok((parent, references.split_off(skip)))
    }

    pub(super) async fn store_draft(
        &self,
        user: i64,
        mail: &Mail,
        letter: &Letter,
        replaces: Option<i64>,
    ) -> CapabilityResult<i64> {
        let drafts = mail.mailbox_by_role(user, Role::Drafts).await?.id;
        let flags = Flags {
            seen: true,
            draft: true,
            ..Flags::default()
        };
        let options = AppendOptions {
            flags,
            internal_date: None,
        };
        let raw = Bytes::from(letter.build(true)?);
        let stored = mail.append(user, drafts, raw, options).await?;
        if let Some(old) = replaces {
            mail.drop_draft(user, old).await?;
        }
        Ok(stored.message_id)
    }

    pub async fn save_mail_draft(
        &self,
        invocation: &Invocation,
        draft: &MailDraft,
        replaces: Option<&str>,
        key: &str,
        call: &CallBlobs,
    ) -> CapabilityResult<String> {
        let (user, mail) = self.owner(invocation).await?;
        check_key(key)?;
        let replaces = replaces.map(number).transpose()?;
        let letter = self.letter((invocation, call), user, mail, draft).await?;
        sqlx::query(EXPIRE)
            .bind(user)
            .bind(unix_now() - KEY_DAYS)
            .execute(&self.db)
            .await?;
        let claimed = sqlx::query(CLAIM)
            .bind(user)
            .bind(key)
            .bind(unix_now())
            .execute(&self.db)
            .await?;
        if claimed.rows_affected() == 0 {
            let earlier: i64 = sqlx::query_scalar(CLAIMED)
                .bind(user)
                .bind(key)
                .fetch_one(&self.db)
                .await?;
            return match earlier {
                0 => Err(CapabilityError::Conflict(
                    "this save is still running".into(),
                )),
                message => Ok(message.to_string()),
            };
        }
        match self.store_draft(user, mail, &letter, replaces).await {
            Ok(message) => {
                sqlx::query(SETTLE)
                    .bind(user)
                    .bind(key)
                    .bind(message)
                    .execute(&self.db)
                    .await?;
                Ok(message.to_string())
            }
            Err(error) => {
                sqlx::query(FORGET)
                    .bind(user)
                    .bind(key)
                    .execute(&self.db)
                    .await?;
                Err(error)
            }
        }
    }
}

fn too_large() -> CapabilityError {
    CapabilityError::Limit("attachments are 20 MiB at most".into())
}
