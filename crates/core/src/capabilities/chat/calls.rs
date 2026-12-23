use serde_json::json;

use super::action::ChatAction;
use crate::capabilities::{Capabilities, CapabilityError, CapabilityResult, Invocation};

pub const CALL_DEVICE: &str = "CALL";
pub const CALL_MEMBER: &str = "org.matrix.msc3401.call.member";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChatCaller {
    pub person: String,
    pub device: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChatCall {
    pub room: String,
    pub participants: Vec<ChatCaller>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChatCallTicket {
    pub id: String,
    pub expires_at: i64,
}

impl Capabilities {
    pub async fn calls_available(&self, invocation: &Invocation) -> CapabilityResult<bool> {
        self.chatter(invocation).await?;
        Ok(self.has_calls)
    }

    pub async fn calls_active(
        &self,
        invocation: &Invocation,
        rooms: &[String],
    ) -> CapabilityResult<Vec<ChatCall>> {
        let (user, chat) = self.chatter(invocation).await?;
        if rooms.len() > 200 {
            return Err(CapabilityError::Invalid("at most 200 rooms".into()));
        }
        let seats = chat.store.call_seats(user, rooms).await?;
        let faces = chat
            .faces(seats.iter().map(|seat| seat.sender.as_str()).collect())
            .await?;
        let mut calls: Vec<ChatCall> = Vec::new();
        for seat in seats {
            let localpart = crate::chat::localpart(&seat.sender).to_lowercase();
            let Some(face) = faces.get(&localpart) else {
                continue;
            };
            let caller = ChatCaller {
                person: face.person.to_string(),
                device: seat.device,
            };
            match calls.last_mut().filter(|call| call.room == seat.room_id) {
                Some(call) => call.participants.push(caller),
                None => calls.push(ChatCall {
                    room: seat.room_id,
                    participants: vec![caller],
                }),
            }
        }
        Ok(calls)
    }

    pub async fn calls_join(
        &self,
        invocation: &Invocation,
        room: &str,
    ) -> CapabilityResult<ChatCallTicket> {
        if !self.has_calls {
            return Err(CapabilityError::Unavailable);
        }
        let (user, chat) = self.unencrypted(invocation, room).await?;
        let (id, expires_at) = chat.store.issue_call_ticket(user, room).await?;
        Ok(ChatCallTicket { id, expires_at })
    }

    pub async fn calls_leave(&self, invocation: &Invocation, room: &str) -> CapabilityResult<()> {
        let (user, chat) = self.inside(invocation, room).await?;
        let usernames = chat.store.usernames(&[user]).await?;
        let Some((_, username)) = usernames.first() else {
            return Err(CapabilityError::NotFound);
        };
        let seats = chat.store.call_seats(user, &[room.to_owned()]).await?;
        let own = seats.into_iter().filter(|seat| {
            seat.device.starts_with(CALL_DEVICE)
                && crate::chat::localpart(&seat.sender).eq_ignore_ascii_case(username)
        });
        for seat in own {
            let action = ChatAction::State {
                room: room.to_owned(),
                kind: CALL_MEMBER.to_owned(),
                key: seat.state_key,
                content: json!({}),
            };
            chat.server()?.perform(user, action).await?;
        }
        Ok(())
    }
}
