use std::collections::HashMap;

use serde_json::{Map, Value, json};

use super::{ChatAction, ChatPort};
use crate::capabilities::{CallBlobs, Capabilities, CapabilityError, CapabilityResult, Invocation};

pub const PORT_DEVICE: &str = "PORT";

const SENT: &str = include_str!("../../../sql/port/chat_sent.sql");
const MOST_MESSAGES: usize = 20;
const MOST_TEXT: usize = 32 * 1024;
const MOST_KEY: usize = 64;
const MOST_MENTIONS: usize = 50;
const MOST_REACTION: usize = 64;
const MOST_FILE: i64 = crate::capabilities::MAX_UPLOAD_BYTES.cast_signed();

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChatContent {
    Text(String),
    Emote(String),
    File { blob: String, caption: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChatMessage {
    pub room: String,
    pub content: ChatContent,
    pub thread: Option<String>,
    pub reply_to: Option<String>,
    pub mentions: Vec<String>,
    pub key: String,
}

fn invalid(what: &str) -> CapabilityError {
    CapabilityError::Invalid(what.to_owned())
}

fn worded(text: &str) -> CapabilityResult<&str> {
    if text.trim().is_empty() || text.len() > MOST_TEXT {
        return Err(invalid("a message has 1 byte to 32 KiB of text"));
    }
    Ok(text)
}

fn transaction(invocation: &Invocation, key: &str) -> CapabilityResult<String> {
    if key.is_empty() || key.len() > MOST_KEY {
        return Err(invalid("a key has 1 to 64 bytes"));
    }
    Ok(format!("{}:{key}", invocation.plugin))
}

fn relation(message: &ChatMessage) -> Option<Value> {
    let reply = |event: &str| json!({ "event_id": event });
    match (&message.thread, &message.reply_to) {
        (Some(root), answered) => Some(json!({
            "rel_type": "m.thread",
            "event_id": root,
            "is_falling_back": answered.is_none(),
            "m.in_reply_to": reply(answered.as_deref().unwrap_or(root)),
        })),
        (None, Some(answered)) => Some(json!({ "m.in_reply_to": reply(answered) })),
        (None, None) => None,
    }
}

impl Capabilities {
    pub(super) async fn unencrypted(
        &self,
        invocation: &Invocation,
        room: &str,
    ) -> CapabilityResult<(i64, &ChatPort)> {
        let (user, chat) = self.inside(invocation, room).await?;
        let encrypted = chat
            .store
            .state_event_for(room, user, "m.room.encryption", "")
            .await?
            .is_some();
        if encrypted {
            return Err(CapabilityError::Conflict(
                "the room is end-to-end encrypted".into(),
            ));
        }
        Ok((user, chat))
    }

    pub(super) async fn address_of(
        &self,
        chat: &ChatPort,
        person: &str,
    ) -> CapabilityResult<(i64, String)> {
        self.addresses_of(chat, &[person.to_owned()])
            .await?
            .pop()
            .ok_or(CapabilityError::NotFound)
    }

    pub(super) async fn addresses_of(
        &self,
        chat: &ChatPort,
        people: &[String],
    ) -> CapabilityResult<Vec<(i64, String)>> {
        let ids = people
            .iter()
            .map(|person| person.parse::<i64>())
            .collect::<Result<Vec<_>, _>>()
            .map_err(|_| CapabilityError::NotFound)?;
        let usernames: HashMap<i64, String> =
            chat.store.usernames(&ids).await?.into_iter().collect();
        let wanted = ids
            .iter()
            .map(|id| usernames.get(id).cloned())
            .collect::<Option<Vec<_>>>()
            .ok_or(CapabilityError::NotFound)?;
        let addresses = chat.server()?.addresses(wanted).await?;
        Ok(ids.into_iter().zip(addresses).collect())
    }

    async fn body_of(
        &self,
        invocation: &Invocation,
        chat: &ChatPort,
        user: i64,
        content: &ChatContent,
        call: &CallBlobs,
    ) -> CapabilityResult<Value> {
        match content {
            ChatContent::Text(text) => Ok(json!({ "msgtype": "m.text", "body": worded(text)? })),
            ChatContent::Emote(text) => Ok(json!({ "msgtype": "m.emote", "body": worded(text)? })),
            ChatContent::File { blob, caption } => {
                let (name, media_type, bytes) =
                    self.blob_file(invocation, blob, call, MOST_FILE).await?;
                let size = bytes.len();
                let kind = match media_type.split('/').next() {
                    Some("image") => "m.image",
                    Some("video") => "m.video",
                    Some("audio") => "m.audio",
                    _ => "m.file",
                };
                let upload = ChatAction::Upload {
                    name: name.clone(),
                    media_type: media_type.clone(),
                    bytes,
                };
                let uri = chat.server()?.perform(user, upload).await?.0;
                let body = if caption.trim().is_empty() {
                    &name
                } else {
                    worded(caption)?
                };
                Ok(json!({
                    "msgtype": kind,
                    "body": body,
                    "filename": name,
                    "url": uri,
                    "info": { "mimetype": media_type, "size": size },
                }))
            }
        }
    }

    async fn mentioned(&self, chat: &ChatPort, people: &[String]) -> CapabilityResult<Value> {
        if people.len() > MOST_MENTIONS {
            return Err(CapabilityError::Limit("at most 50 mentions".into()));
        }
        let found = self.addresses_of(chat, people).await?;
        let addresses: Vec<String> = found.into_iter().map(|(_, address)| address).collect();
        Ok(json!({ "user_ids": addresses }))
    }

    async fn send_one_message(
        &self,
        invocation: &Invocation,
        message: &ChatMessage,
        call: &CallBlobs,
    ) -> CapabilityResult<String> {
        let (user, chat) = self.unencrypted(invocation, &message.room).await?;
        let transaction = transaction(invocation, &message.key)?;
        let sent: Option<String> = sqlx::query_scalar(SENT)
            .bind(user)
            .bind(PORT_DEVICE)
            .bind(&message.room)
            .bind(&transaction)
            .fetch_optional(&self.db)
            .await?;
        if let Some(event) = sent {
            return Ok(event);
        }
        let mut content = self
            .body_of(invocation, chat, user, &message.content, call)
            .await?;
        let mentions = self.mentioned(chat, &message.mentions).await?;
        if let Some(object) = content.as_object_mut() {
            object.insert("m.mentions".to_owned(), mentions);
            if let Some(relates) = relation(message) {
                object.insert("m.relates_to".to_owned(), relates);
            }
        }
        let action = ChatAction::Send {
            room: message.room.clone(),
            kind: "m.room.message".to_owned(),
            content,
            transaction,
        };
        Ok(chat.server()?.perform(user, action).await?.0)
    }

    pub async fn chat_send(
        &self,
        invocation: &Invocation,
        messages: &[ChatMessage],
        call: &CallBlobs,
    ) -> CapabilityResult<Vec<String>> {
        if messages.len() > MOST_MESSAGES {
            return Err(CapabilityError::Limit("at most 20 messages at once".into()));
        }
        let mut sent = Vec::with_capacity(messages.len());
        for message in messages {
            sent.push(self.send_one_message(invocation, message, call).await?);
        }
        Ok(sent)
    }

    pub async fn chat_edit(
        &self,
        invocation: &Invocation,
        room: &str,
        event: &str,
        text: &str,
        key: &str,
    ) -> CapabilityResult<String> {
        let (user, chat) = self.unencrypted(invocation, room).await?;
        let target = chat.store.event(room, user, event).await?;
        let own = self.address_of(chat, &user.to_string()).await?.1;
        if target.sender != own || target.event_type != "m.room.message" {
            return Err(CapabilityError::Denied);
        }
        let mut new = Map::new();
        new.insert("msgtype".to_owned(), json!("m.text"));
        new.insert("body".to_owned(), json!(worded(text)?));
        let action = ChatAction::Send {
            room: room.to_owned(),
            kind: "m.room.message".to_owned(),
            content: json!({
                "msgtype": "m.text",
                "body": format!("* {text}"),
                "m.new_content": new,
                "m.relates_to": { "rel_type": "m.replace", "event_id": event },
            }),
            transaction: transaction(invocation, key)?,
        };
        Ok(chat.server()?.perform(user, action).await?.0)
    }

    pub async fn chat_react(
        &self,
        invocation: &Invocation,
        room: &str,
        event: &str,
        reaction: &str,
        key: &str,
    ) -> CapabilityResult<String> {
        let (user, chat) = self.inside(invocation, room).await?;
        if reaction.is_empty() || reaction.len() > MOST_REACTION {
            return Err(invalid("a reaction has 1 to 64 bytes"));
        }
        chat.store.event(room, user, event).await?;
        let action = ChatAction::Send {
            room: room.to_owned(),
            kind: "m.reaction".to_owned(),
            content: json!({ "m.relates_to": {
                "rel_type": "m.annotation", "event_id": event, "key": reaction,
            } }),
            transaction: transaction(invocation, key)?,
        };
        Ok(chat.server()?.perform(user, action).await?.0)
    }

    pub async fn chat_redact(
        &self,
        invocation: &Invocation,
        room: &str,
        event: &str,
        key: &str,
    ) -> CapabilityResult<()> {
        let (user, chat) = self.inside(invocation, room).await?;
        let action = ChatAction::Redact {
            room: room.to_owned(),
            event: event.to_owned(),
            transaction: transaction(invocation, key)?,
        };
        chat.server()?.perform(user, action).await?;
        Ok(())
    }
}
