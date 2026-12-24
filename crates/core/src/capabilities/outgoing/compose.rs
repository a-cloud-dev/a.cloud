use mail_builder::MessageBuilder;
use mail_builder::headers::address::Address;

use super::written::html_of_document;
use super::{Capabilities, CapabilityError, CapabilityResult, Invocation};
use crate::capabilities::CallBlobs;
use crate::outgoing::parse_address;
use crate::secret::{random_token, unix_now};

const MAX_PEOPLE: usize = 100;
const MAX_SUBJECT_CHARS: usize = 998;
const MAX_BODY_BYTES: usize = 1024 * 1024;
const MAX_ATTACHMENTS: usize = 20;
const MAX_ATTACHED: usize = 20 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MailAddressee {
    pub name: String,
    pub address: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MailAttachment {
    pub blob: String,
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
    pub attachments: Vec<MailAttachment>,
}

struct Loaded {
    name: String,
    media_type: String,
    data: Vec<u8>,
    content_id: Option<String>,
}

pub(super) struct Letter {
    pub sender: String,
    pub author: MailAddressee,
    to: Vec<MailAddressee>,
    cc: Vec<MailAddressee>,
    bcc: Vec<MailAddressee>,
    pub subject: String,
    text: String,
    html: Option<String>,
    attachments: Vec<Loaded>,
}

fn plain(text: &str) -> String {
    text.chars()
        .filter(|c| !c.is_control())
        .collect::<String>()
        .trim()
        .to_owned()
}

fn checked(people: &[MailAddressee]) -> CapabilityResult<Vec<MailAddressee>> {
    people
        .iter()
        .map(|person| {
            Ok(MailAddressee {
                name: plain(&person.name),
                address: parse_address(person.address.trim())?.canonical(),
            })
        })
        .collect()
}

fn listed(people: &[MailAddressee]) -> Vec<Address<'static>> {
    people
        .iter()
        .map(|person| {
            let name = Some(person.name.clone()).filter(|name| !name.is_empty());
            Address::new_address(name, person.address.clone())
        })
        .collect()
}

fn too_large() -> CapabilityError {
    CapabilityError::Limit("attachments are 20 MiB at most".into())
}

impl Letter {
    pub(super) fn recipients(&self) -> Vec<String> {
        let mut all: Vec<String> = [&self.to, &self.cc, &self.bcc]
            .into_iter()
            .flatten()
            .map(|person| person.address.clone())
            .collect();
        all.sort_unstable();
        all.dedup();
        all
    }

    fn check(&self) -> CapabilityResult<()> {
        if self.to.len() + self.cc.len() + self.bcc.len() > MAX_PEOPLE {
            return Err(CapabilityError::Limit("at most 100 recipients".into()));
        }
        let body = self.text.len() + self.html.as_deref().map_or(0, str::len);
        if self.subject.chars().count() > MAX_SUBJECT_CHARS || body > MAX_BODY_BYTES {
            return Err(CapabilityError::Limit("the message is too long".into()));
        }
        Ok(())
    }

    pub(super) fn build(&self) -> CapabilityResult<Vec<u8>> {
        self.check()?;
        let from = MailAddressee {
            name: self.author.name.clone(),
            address: self.sender.clone(),
        };
        let domain = self
            .sender
            .rsplit_once('@')
            .map_or("localhost", |(_, domain)| domain);
        let mut builder = MessageBuilder::new()
            .message_id(format!("{}@{domain}", random_token(24).to_lowercase()))
            .date(unix_now())
            .from(listed(&[from]))
            .reply_to(listed(std::slice::from_ref(&self.author)))
            .subject(plain(&self.subject))
            .text_body(self.text.clone());
        if let Some(html) = &self.html {
            builder = builder.html_body(html.clone());
        }
        if !self.to.is_empty() {
            builder = builder.to(listed(&self.to));
        }
        if !self.cc.is_empty() {
            builder = builder.cc(listed(&self.cc));
        }
        for file in &self.attachments {
            let media = file.media_type.clone();
            builder = match &file.content_id {
                Some(id) => builder.inline(media, plain(id), file.data.clone()),
                None => builder.attachment(media, plain(&file.name), file.data.clone()),
            };
        }
        builder.write_to_vec().map_err(|error| {
            tracing::error!(%error, "a message cannot be written");
            CapabilityError::Unavailable
        })
    }
}

impl Capabilities {
    async fn loaded(
        &self,
        invocation: &Invocation,
        call: &CallBlobs,
        wanted: &[MailAttachment],
    ) -> CapabilityResult<Vec<Loaded>> {
        if wanted.len() > MAX_ATTACHMENTS {
            return Err(CapabilityError::Limit("at most 20 attachments".into()));
        }
        let mut loaded = Vec::with_capacity(wanted.len());
        let mut size = 0;
        for one in wanted {
            let found = self.blob(invocation, &one.blob, call).await?;
            size += usize::try_from(found.size).unwrap_or(usize::MAX);
            if size > MAX_ATTACHED {
                return Err(too_large());
            }
            loaded.push(Loaded {
                data: self.blob_bytes(invocation, &one.blob, call).await?,
                name: found.name,
                media_type: found.media_type,
                content_id: one.content_id.clone(),
            });
        }
        Ok(loaded)
    }

    pub(super) async fn letter(
        &self,
        (invocation, call): (&Invocation, &CallBlobs),
        (sender, author): (String, MailAddressee),
        draft: &MailDraft,
    ) -> CapabilityResult<Letter> {
        let (text, html) = match &draft.document {
            Some(document) => {
                let html = html_of_document(document)?;
                (mailcraft_html::to_text(&html), Some(html))
            }
            None => (draft.text.clone(), None),
        };
        Ok(Letter {
            sender,
            author,
            to: checked(&draft.to)?,
            cc: checked(&draft.cc)?,
            bcc: checked(&draft.bcc)?,
            subject: draft.subject.clone(),
            text,
            html,
            attachments: self.loaded(invocation, call, &draft.attachments).await?,
        })
    }
}

#[cfg(test)]
#[path = "compose_tests.rs"]
mod tests;
