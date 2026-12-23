use serde_json::{Value, json};

use super::{ChatAction, ChatPort, NewChat};
use crate::capabilities::{CallBlobs, Capabilities, CapabilityError, CapabilityResult, Invocation};
use crate::secret::unix_now;

const DIRECT: &str = include_str!("../../../sql/port/chat_direct.sql");
const RESERVE: &str = "INSERT INTO chat_port_keys (user_id, key, created_at) VALUES ($1, $2, $3)
    ON CONFLICT (user_id, key) DO UPDATE SET created_at = excluded.created_at
    WHERE chat_port_keys.room_id IS NULL
        AND chat_port_keys.created_at < excluded.created_at - 60";
const RESERVED: &str = "SELECT room_id FROM chat_port_keys WHERE user_id = $1 AND key = $2";
const FILL: &str = "UPDATE chat_port_keys SET room_id = $3 WHERE user_id = $1 AND key = $2";
const RELEASE: &str = "DELETE FROM chat_port_keys WHERE user_id = $1 AND key = $2";
const MOST_PEOPLE: usize = 50;
const MOST_AVATAR: i64 = 5 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChatMembershipChange {
    Invite,
    Remove,
    Ban,
    Unban,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChatNotify {
    Everything,
    Mentions,
    Nothing,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ChatSettings {
    pub name: Option<String>,
    pub topic: Option<String>,
    pub avatar: Option<String>,
}

impl ChatNotify {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Everything => "all",
            Self::Mentions => "mentions",
            Self::Nothing => "mute",
        }
    }
}

impl Capabilities {
    async fn invited(
        &self,
        chat: &ChatPort,
        user: i64,
        people: &[String],
    ) -> CapabilityResult<Vec<(i64, String)>> {
        if people.len() > MOST_PEOPLE {
            return Err(CapabilityError::Limit("at most 50 people at once".into()));
        }
        let found = self.addresses_of(chat, people).await?;
        Ok(found.into_iter().filter(|(id, _)| *id != user).collect())
    }

    async fn create_once(
        &self,
        chat: &ChatPort,
        user: i64,
        key: &str,
        room: NewChat,
    ) -> CapabilityResult<String> {
        let fresh = sqlx::query(RESERVE)
            .bind(user)
            .bind(key)
            .bind(unix_now())
            .execute(&self.db)
            .await?
            .rows_affected()
            > 0;
        if !fresh {
            let made: Option<String> = sqlx::query_scalar(RESERVED)
                .bind(user)
                .bind(key)
                .fetch_one(&self.db)
                .await?;
            return made
                .ok_or_else(|| CapabilityError::Conflict("this room is being created".into()));
        }
        let made = chat.server()?.perform(user, ChatAction::Create(room)).await;
        let statement = match &made {
            Ok(done) => sqlx::query(FILL).bind(user).bind(key).bind(&done.0),
            Err(_) => sqlx::query(RELEASE).bind(user).bind(key),
        };
        statement.execute(&self.db).await?;
        Ok(made?.0)
    }

    pub async fn chat_create(
        &self,
        invocation: &Invocation,
        name: &str,
        people: &[String],
        is_direct: bool,
        key: &str,
    ) -> CapabilityResult<String> {
        let (user, chat) = self.chatter(invocation).await?;
        let invited = self.invited(chat, user, people).await?;
        if is_direct && invited.len() != 1 {
            return Err(CapabilityError::Invalid(
                "a direct chat has one other person".into(),
            ));
        }
        if key.is_empty() || key.len() > 64 || name.len() > 200 {
            return Err(CapabilityError::Invalid(
                "the key or name is too long".into(),
            ));
        }
        if is_direct {
            let existing: Option<String> = sqlx::query_scalar(DIRECT)
                .bind(user)
                .bind(invited[0].0)
                .fetch_optional(&self.db)
                .await?;
            if let Some(room) = existing {
                return Ok(room);
            }
        }
        let room = NewChat {
            name: name.trim().to_owned(),
            invite: invited.into_iter().map(|(_, address)| address).collect(),
            is_direct,
            is_encrypted: false,
        };
        self.create_once(chat, user, &format!("{}:{key}", invocation.plugin), room)
            .await
    }

    pub async fn chat_join(&self, invocation: &Invocation, room: &str) -> CapabilityResult<()> {
        let (user, chat) = self.chatter(invocation).await?;
        let action = ChatAction::Join(room.to_owned());
        chat.server()?.perform(user, action).await?;
        Ok(())
    }

    pub async fn chat_leave(&self, invocation: &Invocation, room: &str) -> CapabilityResult<()> {
        let (user, chat) = self.chatter(invocation).await?;
        let action = ChatAction::Leave(room.to_owned());
        chat.server()?.perform(user, action).await?;
        Ok(())
    }

    pub async fn chat_change_membership(
        &self,
        invocation: &Invocation,
        room: &str,
        person: &str,
        change: ChatMembershipChange,
    ) -> CapabilityResult<()> {
        let (user, chat) = self.inside(invocation, room).await?;
        let (_, address) = self.address_of(chat, person).await?;
        let room = room.to_owned();
        let moderate = |action| ChatAction::Moderate {
            room: room.clone(),
            address: address.clone(),
            action,
        };
        let action = match change {
            ChatMembershipChange::Invite => ChatAction::Invite {
                room: room.clone(),
                address: address.clone(),
            },
            ChatMembershipChange::Remove => moderate("kick"),
            ChatMembershipChange::Ban => moderate("ban"),
            ChatMembershipChange::Unban => moderate("unban"),
        };
        chat.server()?.perform(user, action).await?;
        Ok(())
    }

    pub async fn chat_set_role(
        &self,
        invocation: &Invocation,
        room: &str,
        person: &str,
        level: i64,
    ) -> CapabilityResult<()> {
        let (user, chat) = self.inside(invocation, room).await?;
        let (_, address) = self.address_of(chat, person).await?;
        let action = ChatAction::Role {
            room: room.to_owned(),
            address,
            level: level.clamp(0, 100),
        };
        chat.server()?.perform(user, action).await?;
        Ok(())
    }

    pub async fn chat_set_room(
        &self,
        invocation: &Invocation,
        room: &str,
        settings: &ChatSettings,
        call: &CallBlobs,
    ) -> CapabilityResult<()> {
        let (user, chat) = self.inside(invocation, room).await?;
        let mut changes: Vec<(&str, Value)> = Vec::new();
        if let Some(name) = &settings.name {
            changes.push(("m.room.name", json!({ "name": name.trim() })));
        }
        if let Some(topic) = &settings.topic {
            changes.push(("m.room.topic", json!({ "topic": topic.trim() })));
        }
        if let Some(blob) = &settings.avatar {
            let (name, media_type, bytes) =
                self.blob_file(invocation, blob, call, MOST_AVATAR).await?;
            if !media_type.starts_with("image/") {
                return Err(CapabilityError::Invalid("an avatar is an image".into()));
            }
            let upload = ChatAction::Upload {
                name,
                media_type,
                bytes,
            };
            let uri = chat.server()?.perform(user, upload).await?.0;
            changes.push(("m.room.avatar", json!({ "url": uri })));
        }
        for (kind, content) in changes {
            let action = ChatAction::State {
                room: room.to_owned(),
                kind: kind.to_owned(),
                key: String::new(),
                content,
            };
            chat.server()?.perform(user, action).await?;
        }
        Ok(())
    }

    pub async fn chat_set_notify(
        &self,
        invocation: &Invocation,
        room: &str,
        notify: ChatNotify,
    ) -> CapabilityResult<()> {
        let (user, chat) = self.inside(invocation, room).await?;
        let action = ChatAction::Notify {
            room: room.to_owned(),
            mode: notify.as_str(),
        };
        chat.server()?.perform(user, action).await?;
        Ok(())
    }

    pub(super) async fn notify_of(
        &self,
        chat: &ChatPort,
        user: i64,
        room: &str,
    ) -> CapabilityResult<String> {
        let stored = chat.store.account_data(user, None, "m.push_rules").await?;
        let has = |kind: &str, id: String| {
            stored
                .as_ref()
                .and_then(|data| data["global"][kind].as_array())
                .is_some_and(|list| list.iter().any(|rule| rule["rule_id"] == id.as_str()))
        };
        Ok(if has("override", format!("acloud-mute-{room}")) {
            "mute"
        } else if has("room", room.to_owned()) {
            "mentions"
        } else {
            "all"
        }
        .to_owned())
    }
}
