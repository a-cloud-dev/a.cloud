use std::collections::HashMap;

use serde_json::Value;
use sqlx::FromRow;

use super::ChatPort;
use super::fold::{Related, fold};
use crate::capabilities::{Capabilities, CapabilityResult};
use crate::chat::localpart;

const EVENTS: &str = include_str!("../../../sql/port/chat_events.sql");
const RELATED: &str = include_str!("../../../sql/port/chat_related.sql");

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChatReaction {
    pub key: String,
    pub count: u32,
    pub people: Vec<String>,
    pub own: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ChatEvent {
    pub id: String,
    pub room: String,
    pub cursor: u64,
    pub sender: String,
    pub person: Option<String>,
    pub sender_name: String,
    pub kind: String,
    pub state_key: Option<String>,
    pub content: Option<String>,
    pub is_edited: bool,
    pub is_redacted: bool,
    pub is_encrypted: bool,
    pub at: u64,
    pub transaction: Option<String>,
    pub thread: Option<String>,
    pub reply_to: Option<String>,
    pub replies: u32,
    pub reactions: Vec<ChatReaction>,
}

#[derive(FromRow)]
pub(super) struct Row {
    pub(super) event_id: String,
    pub(super) room_id: String,
    pub(super) stream_pos: i64,
    pub(super) event_type: String,
    pub(super) state_key: Option<String>,
    pub(super) sender: String,
    pub(super) origin_server_ts: i64,
    pub(super) content: String,
    pub(super) is_redacted: bool,
    pub(super) txn_id: Option<String>,
}

#[derive(Debug, Clone)]
pub(super) struct Face {
    pub(super) person: i64,
    pub(super) name: String,
}

pub(super) type Faces = HashMap<String, Face>;

impl ChatPort {
    pub(super) async fn faces(&self, addresses: Vec<&str>) -> CapabilityResult<Faces> {
        let mut wanted: Vec<String> = addresses.into_iter().map(localpart).collect();
        wanted.sort();
        wanted.dedup();
        let found = self.store.user_ids_of(&wanted).await?;
        let ids: Vec<i64> = found.iter().map(|(id, _)| *id).collect();
        let shown: HashMap<i64, String> =
            self.store.display_names(&ids).await?.into_iter().collect();
        Ok(found
            .into_iter()
            .map(|(person, username)| {
                let name = shown.get(&person).filter(|name| !name.is_empty()).cloned();
                let face = Face {
                    person,
                    name: name.unwrap_or_else(|| username.clone()),
                };
                (username.to_lowercase(), face)
            })
            .collect())
    }
}

impl ChatPort {
    pub(super) async fn typists(&self, room: &str) -> CapabilityResult<Vec<String>> {
        let Ok(server) = self.server() else {
            return Ok(Vec::new());
        };
        let typing = server.typing_in(room);
        let faces = self
            .faces(typing.iter().map(String::as_str).collect())
            .await?;
        Ok(faces
            .into_values()
            .map(|face| face.person.to_string())
            .collect())
    }
}

impl Capabilities {
    pub(super) async fn assembled(
        &self,
        chat: &ChatPort,
        user: i64,
        ids: &[String],
    ) -> CapabilityResult<Vec<ChatEvent>> {
        let rows: Vec<Row> = sqlx::query_as(EVENTS)
            .bind(ids)
            .bind(user)
            .fetch_all(&self.db)
            .await?;
        let rooms: Vec<&str> = rows.iter().map(|row| row.room_id.as_str()).collect();
        let shown: Vec<&str> = rows.iter().map(|row| row.event_id.as_str()).collect();
        let related: Vec<Related> = sqlx::query_as(RELATED)
            .bind(&rooms)
            .bind(&shown)
            .bind(user)
            .fetch_all(&self.db)
            .await?;
        let mut addresses: Vec<&str> = rows.iter().map(|row| row.sender.as_str()).collect();
        addresses.extend(related.iter().map(|found| found.sender.as_str()));
        let faces = chat.faces(addresses).await?;
        Ok(fold(rows, &related, &faces, user))
    }
}

pub(super) fn text_at<'a>(content: &'a Value, path: &str) -> Option<&'a str> {
    content.pointer(path).and_then(Value::as_str)
}
