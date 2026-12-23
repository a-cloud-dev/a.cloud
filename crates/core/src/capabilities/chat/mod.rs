mod action;
mod calls;
mod events;
mod fold;
mod live;
mod manage;
mod media;
mod rooms;
mod send;
mod timeline;

pub use action::{Addressed, ChatAction, ChatDone, ChatServer, NewChat, Performed};
pub use calls::{CALL_DEVICE, CALL_MEMBER, ChatCall, ChatCallTicket, ChatCaller};
pub use events::{ChatEvent, ChatReaction};
pub use live::ChatChanges;
pub use manage::{ChatMembershipChange, ChatNotify, ChatSettings};
pub use rooms::{ChatDetails, ChatMember, ChatRoom, ChatRoomPage};
pub use send::{ChatContent, ChatMessage, PORT_DEVICE};
pub use timeline::{ChatPosition, ChatTimeline};

use std::sync::Arc;

use super::{Capabilities, CapabilityError, CapabilityResult, Invocation};
use crate::chat::{Chat, View};

#[derive(Clone)]
pub(super) struct ChatPort {
    pub(super) store: Chat,
    server: Option<Arc<dyn ChatServer>>,
}

impl ChatPort {
    fn server(&self) -> CapabilityResult<&dyn ChatServer> {
        self.server.as_deref().ok_or(CapabilityError::Unavailable)
    }
}

impl Capabilities {
    pub fn with_chat(self, store: Chat, server: Option<Arc<dyn ChatServer>>) -> Self {
        Self {
            chat: Some(ChatPort { store, server }),
            ..self
        }
    }

    async fn chatter(&self, invocation: &Invocation) -> CapabilityResult<(i64, &ChatPort)> {
        let user = self.require_user(invocation).await?;
        let chat = self.chat.as_ref().ok_or(CapabilityError::Unavailable)?;
        Ok((user, chat))
    }

    async fn inside(
        &self,
        invocation: &Invocation,
        room: &str,
    ) -> CapabilityResult<(i64, &ChatPort)> {
        let (user, chat) = self.chatter(invocation).await?;
        match chat.store.view(room, user).await? {
            View::Joined => Ok((user, chat)),
            View::Left { .. } | View::Invited | View::Outside => Err(CapabilityError::NotFound),
        }
    }
}
