use std::collections::HashMap;

use serde_json::Value;
use sqlx::FromRow;

use super::ChatPort;
use super::events::{ChatEvent, text_at};
use crate::capabilities::{Capabilities, CapabilityError, CapabilityResult, Invocation};
use crate::chat::{Membership, Receipt, UnreadCount, View, localpart};

const ROOMS: &str = include_str!("../../../sql/port/chat_rooms.sql");
const STATE: &str = include_str!("../../../sql/port/chat_room_state.sql");
const OTHERS: &str = include_str!("../../../sql/port/chat_others.sql");
const LATEST: &str = include_str!("../../../sql/port/chat_latest.sql");
const MOST_ROOMS: u32 = 100;
const LAST_ROOM: &str = "\u{10ffff}";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChatRoom {
    pub id: String,
    pub name: String,
    pub topic: String,
    pub kind: String,
    pub avatar: Option<String>,
    pub is_encrypted: bool,
    pub is_invite: bool,
    pub unread: u32,
    pub mentions: u32,
    pub latest: Option<ChatEvent>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChatRoomPage {
    pub items: Vec<ChatRoom>,
    pub next: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChatMember {
    pub person: Option<String>,
    pub address: String,
    pub name: String,
    pub membership: String,
    pub power: i64,
}

#[derive(Debug, Clone)]
pub struct ChatDetails {
    pub room: ChatRoom,
    pub members: Vec<ChatMember>,
    pub can_send: bool,
    pub can_invite: bool,
    pub can_manage: bool,
    pub notify: String,
    pub receipts: Vec<(String, String, u64)>,
    pub typing: Vec<String>,
}

#[derive(FromRow)]
struct Listed {
    room_id: String,
    kind: String,
    membership: String,
    latest_pos: i64,
}

type State = HashMap<(String, String), Value>;

fn said<'a>(state: &'a State, room: &str, kind: &str, path: &str) -> Option<&'a str> {
    text_at(state.get(&(room.to_owned(), kind.to_owned()))?, path)
}

fn level(state: &State, room: &str, user: &str) -> i64 {
    if said(state, room, "m.room.create", "/creator") == Some(user) {
        return 100;
    }
    let Some(levels) = state.get(&(room.to_owned(), "m.room.power_levels".to_owned())) else {
        return 0;
    };
    levels
        .pointer("/users")
        .and_then(|users| users.get(user))
        .and_then(Value::as_i64)
        .or_else(|| levels.get("users_default").and_then(Value::as_i64))
        .unwrap_or(0)
}

fn needed(state: &State, room: &str, key: &str, otherwise: i64) -> i64 {
    state
        .get(&(room.to_owned(), "m.room.power_levels".to_owned()))
        .and_then(|levels| levels.get(key))
        .and_then(Value::as_i64)
        .unwrap_or(otherwise)
}

fn count(value: i64) -> u32 {
    u32::try_from(value).unwrap_or(u32::MAX)
}

fn place(after: Option<&str>) -> CapabilityResult<(i64, String)> {
    let Some(after) = after else {
        return Ok((i64::MAX, LAST_ROOM.to_owned()));
    };
    after
        .split_once('.')
        .and_then(|(at, room)| Some((at.parse().ok()?, room.to_owned())))
        .ok_or_else(|| CapabilityError::Invalid("not a room cursor".into()))
}

impl Capabilities {
    async fn room_state(&self, rooms: &[String]) -> CapabilityResult<State> {
        let rows: Vec<(String, String, String, String)> = sqlx::query_as(STATE)
            .bind(rooms)
            .fetch_all(&self.db)
            .await?;
        Ok(rows
            .into_iter()
            .map(|(room, kind, content, sender)| {
                let mut content = serde_json::from_str(&content).unwrap_or(Value::Null);
                if kind == "m.room.create"
                    && let Some(create) = content.as_object_mut()
                {
                    create.insert("creator".to_owned(), Value::String(sender));
                }
                ((room, kind), content)
            })
            .collect())
    }

    async fn heroes(
        &self,
        chat: &ChatPort,
        user: i64,
        rooms: &[String],
    ) -> CapabilityResult<HashMap<String, Vec<String>>> {
        let others: Vec<(String, i64)> = sqlx::query_as(OTHERS)
            .bind(rooms)
            .bind(user)
            .fetch_all(&self.db)
            .await?;
        let ids: Vec<i64> = others.iter().map(|(_, id)| *id).collect();
        let names: HashMap<i64, String> =
            chat.store.display_names(&ids).await?.into_iter().collect();
        let usernames: HashMap<i64, String> =
            chat.store.usernames(&ids).await?.into_iter().collect();
        let mut heroes: HashMap<String, Vec<String>> = HashMap::new();
        for (room, id) in others {
            let name = names.get(&id).filter(|name| !name.is_empty());
            if let Some(name) = name.or_else(|| usernames.get(&id)) {
                heroes.entry(room).or_default().push(name.clone());
            }
        }
        Ok(heroes)
    }

    async fn latest(
        &self,
        chat: &ChatPort,
        user: i64,
        rooms: &[String],
    ) -> CapabilityResult<HashMap<String, ChatEvent>> {
        let ids: Vec<String> = sqlx::query_scalar(LATEST)
            .bind(rooms)
            .bind(user)
            .fetch_all(&self.db)
            .await?;
        let events = self.assembled(chat, user, &ids).await?;
        Ok(events
            .into_iter()
            .map(|event| (event.room.clone(), event))
            .collect())
    }

    async fn described(
        &self,
        chat: &ChatPort,
        user: i64,
        listed: &[Listed],
    ) -> CapabilityResult<Vec<ChatRoom>> {
        let rooms: Vec<String> = listed.iter().map(|room| room.room_id.clone()).collect();
        let state = self.room_state(&rooms).await?;
        let heroes = self.heroes(chat, user, &rooms).await?;
        let mut latest = self.latest(chat, user, &rooms).await?;
        let unread: HashMap<String, UnreadCount> = chat
            .store
            .unread_counts(user)
            .await?
            .into_iter()
            .map(|found| (found.room_id.clone(), found))
            .collect();
        Ok(listed
            .iter()
            .map(|room| {
                let id = room.room_id.as_str();
                let named = said(&state, id, "m.room.name", "/name").unwrap_or_default();
                let counted = unread.get(id);
                ChatRoom {
                    id: id.to_owned(),
                    name: if named.is_empty() {
                        heroes
                            .get(id)
                            .map(|names| names.join(", "))
                            .unwrap_or_default()
                    } else {
                        named.to_owned()
                    },
                    topic: said(&state, id, "m.room.topic", "/topic")
                        .unwrap_or_default()
                        .to_owned(),
                    kind: room.kind.clone(),
                    avatar: said(&state, id, "m.room.avatar", "/url").map(str::to_owned),
                    is_encrypted: state
                        .contains_key(&(id.to_owned(), "m.room.encryption".to_owned())),
                    is_invite: room.membership == "invite",
                    unread: counted.map_or(0, |found| count(found.notification_count)),
                    mentions: counted.map_or(0, |found| count(found.highlight_count)),
                    latest: latest.remove(id),
                }
            })
            .collect())
    }

    pub async fn chat_rooms(
        &self,
        invocation: &Invocation,
        after: Option<&str>,
        limit: u32,
    ) -> CapabilityResult<ChatRoomPage> {
        let (user, chat) = self.chatter(invocation).await?;
        let (at, room) = place(after)?;
        let limit = limit.clamp(1, MOST_ROOMS);
        let mut listed: Vec<Listed> = sqlx::query_as(ROOMS)
            .bind(user)
            .bind(None::<Vec<String>>)
            .bind(at)
            .bind(room)
            .bind(i64::from(limit) + 1)
            .fetch_all(&self.db)
            .await?;
        let has_more = listed.len() > limit as usize;
        listed.truncate(limit as usize);
        let next = listed
            .last()
            .filter(|_| has_more)
            .map(|last| format!("{}.{}", last.latest_pos, last.room_id));
        let items = self.described(chat, user, &listed).await?;
        Ok(ChatRoomPage { items, next })
    }

    pub async fn chat_summaries(
        &self,
        invocation: &Invocation,
        rooms: &[String],
    ) -> CapabilityResult<Vec<ChatRoom>> {
        let (user, chat) = self.chatter(invocation).await?;
        if rooms.len() > MOST_ROOMS as usize {
            return Err(CapabilityError::Limit("at most 100 rooms at once".into()));
        }
        let listed: Vec<Listed> = sqlx::query_as(ROOMS)
            .bind(user)
            .bind(rooms)
            .bind(i64::MAX)
            .bind(LAST_ROOM)
            .bind(i64::from(MOST_ROOMS))
            .fetch_all(&self.db)
            .await?;
        self.described(chat, user, &listed).await
    }

    async fn members_of(
        &self,
        chat: &ChatPort,
        user: i64,
        room: &str,
        state: &State,
    ) -> CapabilityResult<Vec<ChatMember>> {
        let events = chat.store.members(room, user, None).await?;
        let keys: Vec<&str> = events
            .iter()
            .filter_map(|event| event.state_key.as_deref())
            .collect();
        let faces = chat.faces(keys).await?;
        Ok(events
            .iter()
            .filter_map(|event| {
                let address = event.state_key.as_deref()?;
                let membership = text_at(&event.content, "/membership")?;
                if membership != Membership::Join.as_str()
                    && membership != Membership::Invite.as_str()
                    && membership != Membership::Ban.as_str()
                {
                    return None;
                }
                let face = faces.get(&localpart(address));
                Some(ChatMember {
                    person: face.map(|face| face.person.to_string()),
                    name: face.map_or_else(|| address.to_owned(), |face| face.name.clone()),
                    membership: membership.to_owned(),
                    power: level(state, room, address),
                    address: address.to_owned(),
                })
            })
            .collect())
    }

    pub async fn chat_room(
        &self,
        invocation: &Invocation,
        room: &str,
    ) -> CapabilityResult<ChatDetails> {
        let (user, chat) = self.chatter(invocation).await?;
        if chat.store.view(room, user).await? != View::Joined {
            return Err(CapabilityError::NotFound);
        }
        let summary = self
            .chat_summaries(invocation, &[room.to_owned()])
            .await?
            .pop()
            .ok_or(CapabilityError::NotFound)?;
        let state = self.room_state(std::slice::from_ref(&summary.id)).await?;
        let members = self.members_of(chat, user, room, &state).await?;
        let own = members
            .iter()
            .find(|member| member.person.as_deref() == Some(&user.to_string()));
        let power = own.map_or(0, |member| member.power);
        let receipts = self.receipts_seen(chat, user, room).await?;
        let typing = chat.typists(room).await?;
        Ok(ChatDetails {
            can_send: !summary.is_encrypted && power >= needed(&state, room, "events_default", 0),
            can_invite: power >= needed(&state, room, "invite", 0),
            can_manage: power >= needed(&state, room, "state_default", 50),
            notify: self.notify_of(chat, user, room).await?,
            receipts,
            typing,
            members,
            room: summary,
        })
    }

    async fn receipts_seen(
        &self,
        chat: &ChatPort,
        user: i64,
        room: &str,
    ) -> CapabilityResult<Vec<(String, String, u64)>> {
        let found: Vec<Receipt> = chat.store.room_receipts(room, user).await?;
        let ids: Vec<i64> = found.iter().map(|receipt| receipt.user_id).collect();
        Ok(found
            .into_iter()
            .zip(ids)
            .filter(|(receipt, _)| receipt.thread_id.is_empty())
            .map(|(receipt, id)| (id.to_string(), receipt.event_id, receipt.ts.unsigned_abs()))
            .collect())
    }
}
