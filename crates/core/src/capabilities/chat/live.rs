use std::time::{SystemTime, UNIX_EPOCH};

use super::ChatAction;
use crate::capabilities::{Capabilities, CapabilityError, CapabilityResult, Invocation};

const MOST_MARKS: usize = 100;
const MOST_CHANGED: usize = 200;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChatChanges {
    pub rooms: Vec<String>,
    pub token: String,
    pub is_reset: bool,
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| {
            i64::try_from(elapsed.as_millis()).unwrap_or(i64::MAX)
        })
}

fn since(token: &str) -> CapabilityResult<(i64, i64)> {
    token
        .split_once('.')
        .and_then(|(events, other)| Some((events.parse().ok()?, other.parse().ok()?)))
        .ok_or_else(|| CapabilityError::Invalid("not a change token".into()))
}

impl Capabilities {
    pub async fn chat_mark_read(
        &self,
        invocation: &Invocation,
        marks: &[(String, String)],
    ) -> CapabilityResult<()> {
        if marks.len() > MOST_MARKS {
            return Err(CapabilityError::Limit("at most 100 rooms at once".into()));
        }
        for (room, event) in marks {
            let (user, chat) = self.inside(invocation, room).await?;
            chat.store
                .set_read_markers(room, user, Some(event), Some(event), None, now_ms())
                .await?;
        }
        Ok(())
    }

    pub async fn chat_set_typing(
        &self,
        invocation: &Invocation,
        room: &str,
        is_typing: bool,
    ) -> CapabilityResult<()> {
        let (user, chat) = self.inside(invocation, room).await?;
        let action = ChatAction::Typing {
            room: room.to_owned(),
            is_typing,
        };
        chat.server()?.perform(user, action).await?;
        Ok(())
    }

    pub async fn chat_who_types(
        &self,
        invocation: &Invocation,
        room: &str,
    ) -> CapabilityResult<Vec<String>> {
        let (_, chat) = self.inside(invocation, room).await?;
        chat.typists(room).await
    }

    pub async fn chat_changes(
        &self,
        invocation: &Invocation,
        token: Option<&str>,
    ) -> CapabilityResult<ChatChanges> {
        let (user, chat) = self.chatter(invocation).await?;
        let events = chat.store.max_stream_pos().await?;
        let other = chat.store.max_ephemeral_pos().await?;
        let next = format!("{events}.{other}");
        let Some(token) = token else {
            return Ok(ChatChanges {
                rooms: Vec::new(),
                token: next,
                is_reset: false,
            });
        };
        let (events, other) = since(token)?;
        let mut rooms: Vec<String> = chat
            .store
            .rooms_changed_since(user, events)
            .await?
            .into_iter()
            .map(|room| room.room_id)
            .collect();
        let receipts = chat.store.receipts_since(user, other).await?;
        rooms.extend(receipts.into_iter().map(|receipt| receipt.room_id));
        rooms.sort();
        rooms.dedup();
        let is_reset = rooms.len() > MOST_CHANGED;
        if is_reset {
            rooms.clear();
        }
        Ok(ChatChanges {
            rooms,
            token: next,
            is_reset,
        })
    }
}
