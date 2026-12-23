use std::cell::RefCell;

use mail_parser::{Message, MessageParser, PartKind};
use mailcraft_html::{MAX_INPUT, parse, text_blocks};
use serde_json::{Value, json};

use super::blocks::{Drawing, Picture};
use super::content::attached;
use super::{Capabilities, CapabilityError, CapabilityResult, Invocation};

const MAX_TEXT: usize = MAX_INPUT;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MailDisplay {
    pub message: String,
    pub blocks: String,
    pub remote: Vec<String>,
    pub is_cut: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MailAddresses<'a> {
    pub base: &'a str,
    pub show_remote: bool,
}

pub(super) fn html_of(message: &Message<'_>) -> Option<String> {
    let has_html = message
        .html_body()
        .any(|part| matches!(part.kind(), PartKind::Html));
    has_html
        .then(|| message.body_html(0))
        .flatten()
        .map(std::borrow::Cow::into_owned)
}

fn part_index(message: &Message<'_>, content_id: &str) -> Option<usize> {
    attached(message)
        .iter()
        .position(|part| part.content_id() == Some(content_id))
}

pub(super) fn drawn(
    raw: &[u8],
    addresses: Option<MailAddresses<'_>>,
) -> (Vec<Value>, Vec<String>, bool) {
    let Some(message) = MessageParser::default().parse(raw) else {
        return (Vec::new(), Vec::new(), false);
    };
    let remote = RefCell::new(Vec::new());
    let address = |picture: Picture<'_>| match picture {
        Picture::Inline(id) => {
            let index = part_index(&message, id)?;
            Some(json!(format!("{}/parts/{index}", addresses?.base)))
        }
        Picture::Remote(source) => {
            let mut remote = remote.borrow_mut();
            remote.push(source.to_owned());
            let shown = addresses.filter(|a| a.show_remote)?;
            Some(json!(format!(
                "{}/pictures/{}",
                shown.base,
                remote.len() - 1
            )))
        }
    };
    let mut drawing = Drawing::new(&address);
    let (found, long) = match html_of(&message) {
        Some(html) => (parse(&html), html.len() > MAX_INPUT),
        None => {
            let text = message.body_text(0).unwrap_or_default();
            let mut end = text.len().min(MAX_TEXT);
            while !text.is_char_boundary(end) {
                end -= 1;
            }
            (text_blocks(&text[..end]), end < text.len())
        }
    };
    let blocks = drawing.blocks(&found);
    let is_cut = drawing.cut || long;
    (blocks, remote.take(), is_cut)
}

impl Capabilities {
    pub async fn mail_display(
        &self,
        invocation: &Invocation,
        message: &str,
        addresses: Option<MailAddresses<'_>>,
    ) -> CapabilityResult<MailDisplay> {
        let (user, _) = self.owner(invocation).await?;
        let (raw, _) = self.raw_message(user, message).await?;
        let base = addresses.map(|a| (a.base.to_owned(), a.show_remote));
        let (blocks, remote, is_cut) = tokio::task::spawn_blocking(move || {
            let addresses = base.as_ref().map(|(base, show_remote)| MailAddresses {
                base,
                show_remote: *show_remote,
            });
            drawn(&raw, addresses)
        })
        .await
        .map_err(|error| {
            tracing::error!(%error, "a message cannot be drawn");
            CapabilityError::Unavailable
        })?;
        Ok(MailDisplay {
            message: message.to_owned(),
            blocks: Value::Array(blocks).to_string(),
            remote,
            is_cut,
        })
    }
}

#[cfg(test)]
#[path = "display_tests.rs"]
mod tests;
