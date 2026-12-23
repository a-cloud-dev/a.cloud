use std::future::Future;
use std::pin::Pin;

use serde_json::Value;

use crate::capabilities::CapabilityResult;

#[derive(Debug, Clone, PartialEq)]
pub struct NewChat {
    pub name: String,
    pub invite: Vec<String>,
    pub is_direct: bool,
    pub is_encrypted: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ChatAction {
    Send {
        room: String,
        kind: String,
        content: Value,
        transaction: String,
    },
    Redact {
        room: String,
        event: String,
        transaction: String,
    },
    State {
        room: String,
        kind: String,
        key: String,
        content: Value,
    },
    Role {
        room: String,
        address: String,
        level: i64,
    },
    Create(NewChat),
    Invite {
        room: String,
        address: String,
    },
    Join(String),
    Leave(String),
    Moderate {
        room: String,
        address: String,
        action: &'static str,
    },
    Typing {
        room: String,
        is_typing: bool,
    },
    Notify {
        room: String,
        mode: &'static str,
    },
    Upload {
        name: String,
        media_type: String,
        bytes: Vec<u8>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChatDone(pub String);

pub type Performed<'a> = Pin<Box<dyn Future<Output = CapabilityResult<ChatDone>> + Send + 'a>>;

pub type Addressed<'a> = Pin<Box<dyn Future<Output = CapabilityResult<Vec<String>>> + Send + 'a>>;

pub trait ChatServer: Send + Sync {
    fn perform(&self, user_id: i64, action: ChatAction) -> Performed<'_>;

    fn addresses(&self, usernames: Vec<String>) -> Addressed<'_>;

    fn typing_in(&self, room: &str) -> Vec<String>;
}
