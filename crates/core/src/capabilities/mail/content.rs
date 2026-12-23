use futures_util::TryStreamExt;
use mail_parser::{AddressList, Message, MessageParser, MessagePart, PartKind};

use super::{
    Capabilities, CapabilityError, CapabilityResult, Invocation, MailAddressee, MailHeader, number,
    numbers,
};
use crate::capabilities::{BlobUpload, CallBlobs, PluginBlob};

const HEADERS: &str = include_str!("../../../sql/port/mail_headers_by_id.sql");
const RAW: &str = "SELECT blob, size, subject FROM mail_messages WHERE user_id = $1 AND id = $2";

const MAX_MESSAGES: usize = 20;
const MAX_TEXT_BYTES: usize = 200 * 1024;
const MAX_ALL_BODIES: usize = 600 * 1024;
const MAX_PEOPLE: usize = 100;
const MAX_PARTS: usize = 100;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MailPart {
    pub index: u32,
    pub name: String,
    pub media_type: String,
    pub size: u64,
    pub content_id: Option<String>,
    pub is_inline: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MailMessage {
    pub header: MailHeader,
    pub message_id: Option<String>,
    pub from: Option<MailAddressee>,
    pub reply_to: Vec<MailAddressee>,
    pub to: Vec<MailAddressee>,
    pub cc: Vec<MailAddressee>,
    pub bcc: Vec<MailAddressee>,
    pub text: String,
    pub html: Option<String>,
    pub parts: Vec<MailPart>,
    pub is_truncated: bool,
}

fn people(list: Option<AddressList<'_>>) -> Vec<MailAddressee> {
    list.map(|list| {
        list.mailboxes()
            .filter_map(|one| {
                Some(MailAddressee {
                    name: one.name().unwrap_or_default().to_owned(),
                    address: one.address()?.to_owned(),
                })
            })
            .take(MAX_PEOPLE)
            .collect()
    })
    .unwrap_or_default()
}

fn media_type(part: &MessagePart<'_>) -> String {
    part.content_type()
        .map(|found| match found.subtype() {
            Some(subtype) => format!("{}/{subtype}", found.ctype()).to_ascii_lowercase(),
            None => found.ctype().to_ascii_lowercase(),
        })
        .filter(|found| found.len() <= 127)
        .unwrap_or_else(|| "application/octet-stream".to_owned())
}

pub(super) fn attached<'m>(message: &'m Message<'m>) -> Vec<MessagePart<'m>> {
    message.attachments().take(MAX_PARTS).collect()
}

pub(super) fn part_of(index: usize, part: &MessagePart<'_>) -> MailPart {
    let media_type = media_type(part);
    let extension = media_type.rsplit('/').next().unwrap_or("bin");
    let name = part.attachment_name().map_or_else(
        || format!("attachment-{}.{extension}", index + 1),
        |name| name.chars().filter(|c| !c.is_control()).take(200).collect(),
    );
    MailPart {
        index: u32::try_from(index).unwrap_or(u32::MAX),
        name,
        size: part.decoded_len() as u64,
        content_id: part.content_id().map(str::to_owned),
        is_inline: part
            .content_disposition()
            .is_some_and(|disposition| disposition.is_inline()),
        media_type,
    }
}

fn cut(text: &str, room: usize) -> (String, bool) {
    if text.len() <= room {
        return (text.to_owned(), false);
    }
    let mut end = room;
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    (text[..end].to_owned(), true)
}

fn read(header: MailHeader, raw: &[u8], room: &mut usize) -> MailMessage {
    let parsed = MessageParser::default().parse(raw);
    let message = parsed.as_ref();
    let mut take = |found: Option<std::borrow::Cow<'_, str>>| {
        let (text, cut_off) = cut(&found.unwrap_or_default(), MAX_TEXT_BYTES.min(*room));
        *room -= text.len();
        (text, cut_off)
    };
    let has_html = message.is_some_and(|message| {
        message
            .html_body()
            .any(|part| matches!(part.kind(), PartKind::Html))
    });
    let (text, text_cut) = take(message.and_then(|message| message.body_text(0)));
    let (html, html_cut) = take(
        message
            .filter(|_| has_html)
            .and_then(|message| message.body_html(0)),
    );
    MailMessage {
        header,
        message_id: message.and_then(|m| m.message_id()).map(str::to_owned),
        from: people(message.and_then(|m| m.from())).into_iter().next(),
        reply_to: people(message.and_then(|m| m.reply_to())),
        to: people(message.and_then(|m| m.to())),
        cc: people(message.and_then(|m| m.cc())),
        bcc: people(message.and_then(|m| m.bcc())),
        text,
        html: has_html.then_some(html),
        parts: message
            .map(|message| {
                attached(message)
                    .into_iter()
                    .enumerate()
                    .map(|(index, part)| part_of(index, &part))
                    .collect()
            })
            .unwrap_or_default(),
        is_truncated: text_cut || html_cut,
    }
}

impl Capabilities {
    pub(super) async fn whole_blob(&self, hash: &str) -> CapabilityResult<Vec<u8>> {
        let unreadable = |error: &dyn std::fmt::Display| {
            tracing::error!(%error, "a stored message cannot be read");
            CapabilityError::Unavailable
        };
        let stream = self
            .blobs()?
            .read(hash, 0, u64::MAX)
            .await
            .map_err(|error| unreadable(&error))?;
        let chunks: Vec<_> = stream.try_collect().await.map_err(|e| unreadable(&e))?;
        Ok(chunks.concat())
    }

    pub(super) async fn raw_message(
        &self,
        user: i64,
        message: &str,
    ) -> CapabilityResult<(Vec<u8>, String)> {
        let (hash, _, subject): (String, i64, String) = sqlx::query_as(RAW)
            .bind(user)
            .bind(number(message)?)
            .fetch_optional(&self.db)
            .await?
            .ok_or(CapabilityError::NotFound)?;
        Ok((self.whole_blob(&hash).await?, subject))
    }

    pub async fn mail_messages(
        &self,
        invocation: &Invocation,
        ids: &[String],
    ) -> CapabilityResult<Vec<MailMessage>> {
        let (user, _) = self.owner(invocation).await?;
        let headers: Vec<MailHeader> = sqlx::query_as(HEADERS)
            .bind(user)
            .bind(numbers(ids, MAX_MESSAGES)?)
            .fetch_all(&self.db)
            .await?;
        let mut room = MAX_ALL_BODIES;
        let mut messages = Vec::with_capacity(headers.len());
        for header in headers {
            let (raw, _) = self.raw_message(user, &header.id.to_string()).await?;
            messages.push(read(header, &raw, &mut room));
        }
        Ok(messages)
    }

    async fn as_blob(
        &self,
        invocation: &Invocation,
        (name, media_type): (&str, &str),
        data: &[u8],
        call: &mut CallBlobs,
    ) -> CapabilityResult<PluginBlob> {
        let mut upload = BlobUpload::start(name, media_type)?;
        upload.write(data).await?;
        self.finish_upload(invocation, upload, call).await
    }

    pub async fn open_mail_part(
        &self,
        invocation: &Invocation,
        message: &str,
        index: u32,
        call: &mut CallBlobs,
    ) -> CapabilityResult<PluginBlob> {
        let (user, _) = self.owner(invocation).await?;
        let (raw, _) = self.raw_message(user, message).await?;
        let parsed = MessageParser::default()
            .parse(&raw)
            .ok_or(CapabilityError::NotFound)?;
        let parts = attached(&parsed);
        let part = parts.get(index as usize).ok_or(CapabilityError::NotFound)?;
        let found = part_of(index as usize, part);
        let named = (found.name.as_str(), found.media_type.as_str());
        self.as_blob(invocation, named, &part.decoded(), call).await
    }

    pub async fn mail_source(
        &self,
        invocation: &Invocation,
        message: &str,
        call: &mut CallBlobs,
    ) -> CapabilityResult<PluginBlob> {
        let (user, _) = self.owner(invocation).await?;
        let (raw, _) = self.raw_message(user, message).await?;
        let named = ("message.eml", "message/rfc822");
        self.as_blob(invocation, named, &raw, call).await
    }
}
