use mail_builder::MessageBuilder;
use mail_builder::headers::address::Address;

use super::{CapabilityError, CapabilityResult, MailAddressee, canonical};
use crate::secret::random_token;

const MAX_PEOPLE: usize = 100;
const MAX_SUBJECT_CHARS: usize = 998;
const MAX_BODY_BYTES: usize = 1024 * 1024;

pub(super) struct Loaded {
    pub name: String,
    pub media_type: String,
    pub data: Vec<u8>,
    pub content_id: Option<String>,
}

pub(super) struct Letter {
    pub from: MailAddressee,
    pub to: Vec<MailAddressee>,
    pub cc: Vec<MailAddressee>,
    pub bcc: Vec<MailAddressee>,
    pub subject: String,
    pub text: String,
    pub html: Option<String>,
    pub parent: Option<String>,
    pub references: Vec<String>,
    pub attachments: Vec<Loaded>,
    pub message_id: String,
    pub date: i64,
}

fn plain(text: &str) -> String {
    text.chars()
        .filter(|c| !c.is_control())
        .collect::<String>()
        .trim()
        .to_owned()
}

pub(super) fn checked(people: &[MailAddressee]) -> CapabilityResult<Vec<MailAddressee>> {
    people
        .iter()
        .map(|person| {
            Ok(MailAddressee {
                name: plain(&person.name),
                address: canonical(person.address.trim())?,
            })
        })
        .collect()
}

pub(super) fn new_message_id(from: &str) -> String {
    let domain = from
        .rsplit_once('@')
        .map_or("localhost", |(_, domain)| domain);
    format!("{}@{domain}", random_token(24).to_lowercase())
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

    pub(super) fn build(&self, with_bcc: bool) -> CapabilityResult<Vec<u8>> {
        self.check()?;
        let listed = |people: &[MailAddressee]| -> Vec<Address<'static>> {
            people
                .iter()
                .map(|person| {
                    let name = Some(person.name.clone()).filter(|name| !name.is_empty());
                    Address::new_address(name, person.address.clone())
                })
                .collect()
        };
        let mut builder = MessageBuilder::new()
            .message_id(self.message_id.clone())
            .date(self.date)
            .from(listed(std::slice::from_ref(&self.from)))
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
        if with_bcc && !self.bcc.is_empty() {
            builder = builder.bcc(listed(&self.bcc));
        }
        if let Some(parent) = &self.parent {
            builder = builder.in_reply_to(parent.clone());
        }
        if !self.references.is_empty() {
            builder = builder.references(self.references.clone());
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
