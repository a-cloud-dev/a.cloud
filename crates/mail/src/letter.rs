use acloud_base::secret::{random_token, unix_now};
use mail_builder::MessageBuilder;
use mail_builder::headers::address::Address;

use crate::written::html_of_document;
use crate::{Error, Result, parse_address};

const MAX_PEOPLE: usize = 100;
const MAX_SUBJECT_CHARS: usize = 998;
const MAX_BODY_BYTES: usize = 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Person {
    pub name: String,
    pub address: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct File {
    pub name: String,
    pub media_type: String,
    pub data: Vec<u8>,
    pub content_id: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Draft {
    pub to: Vec<Person>,
    pub cc: Vec<Person>,
    pub bcc: Vec<Person>,
    pub subject: String,
    pub text: String,
    pub document: Option<String>,
    pub files: Vec<File>,
}

#[derive(Debug)]
pub struct Letter {
    pub subject: String,
    pub recipients: Vec<String>,
    pub content: Vec<u8>,
}

fn plain(text: &str) -> String {
    let shown: String = text.chars().filter(|c| !c.is_control()).collect();
    shown.trim().to_owned()
}

fn named(name: &str, address: String) -> Address<'static> {
    Address::new_address(Some(plain(name)).filter(|name| !name.is_empty()), address)
}

fn checked(people: &[Person]) -> Result<Vec<(Address<'static>, String)>> {
    people
        .iter()
        .map(|person| {
            let address = parse_address(person.address.trim())?;
            Ok((named(&person.name, address.clone()), address))
        })
        .collect()
}

fn bodies(draft: &Draft) -> Result<(String, Option<String>)> {
    let (text, html) = match &draft.document {
        Some(document) => {
            let html = html_of_document(document)?;
            (mailcraft_html::to_text(&html), Some(html))
        }
        None => (draft.text.clone(), None),
    };
    let size = text.len() + html.as_deref().map_or(0, str::len);
    if draft.subject.chars().count() > MAX_SUBJECT_CHARS || size > MAX_BODY_BYTES {
        return Err(Error::Limit("the message is too long"));
    }
    Ok((text, html))
}

pub fn compose(sender: &str, author: &Person, draft: &Draft) -> Result<Letter> {
    if draft.to.len() + draft.cc.len() + draft.bcc.len() > MAX_PEOPLE {
        return Err(Error::Limit("at most 100 recipients"));
    }
    let (text, html) = bodies(draft)?;
    let domain = sender.rsplit_once('@').map_or("localhost", |(_, d)| d);
    let mut builder = MessageBuilder::new()
        .message_id(format!("{}@{domain}", random_token(24).to_lowercase()))
        .date(unix_now())
        .from(named(&author.name, sender.to_owned()))
        .reply_to(named(&author.name, author.address.clone()))
        .subject(plain(&draft.subject))
        .text_body(text);
    if let Some(html) = html {
        builder = builder.html_body(html);
    }
    let (to, mut recipients): (Vec<_>, Vec<_>) = checked(&draft.to)?.into_iter().unzip();
    if !to.is_empty() {
        builder = builder.to(to);
    }
    let (cc, copied): (Vec<_>, Vec<_>) = checked(&draft.cc)?.into_iter().unzip();
    if !cc.is_empty() {
        builder = builder.cc(cc);
    }
    recipients.extend(copied);
    recipients.extend(checked(&draft.bcc)?.into_iter().map(|(_, address)| address));
    recipients.sort_unstable();
    recipients.dedup();
    if recipients.is_empty() {
        return Err(Error::Invalid("there is no recipient"));
    }
    for file in &draft.files {
        let (media, data) = (file.media_type.as_str(), file.data.as_slice());
        builder = match &file.content_id {
            Some(id) => builder.inline(media, plain(id), data),
            None => builder.attachment(media, plain(&file.name), data),
        };
    }
    let content = builder.write_to_vec().map_err(|error| {
        tracing::error!(%error, "a message cannot be written");
        acloud_base::Error::from(error)
    })?;
    Ok(Letter {
        subject: draft.subject.clone(),
        recipients,
        content,
    })
}

#[cfg(test)]
#[path = "letter_tests.rs"]
mod tests;
