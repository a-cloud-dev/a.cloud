use super::events::ChatEvent;
use crate::capabilities::{Capabilities, CapabilityError, CapabilityResult, Invocation};
use crate::chat::View;

const BEFORE: &str = include_str!("../../../sql/port/chat_timeline_before.sql");
const AFTER: &str = include_str!("../../../sql/port/chat_timeline_after.sql");
const THREAD_BEFORE: &str = include_str!("../../../sql/port/chat_thread_before.sql");
const THREAD_AFTER: &str = include_str!("../../../sql/port/chat_thread_after.sql");
const SEARCH: &str = include_str!("../../../sql/port/chat_search.sql");
const SEARCH_RECENT: &str = include_str!("../../../sql/port/chat_search_recent.sql");
const MOST_EVENTS: u32 = 100;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChatPosition {
    Newest,
    Before(String),
    After(String),
    Around(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChatTimeline {
    pub events: Vec<ChatEvent>,
    pub previous: Option<String>,
    pub next: Option<String>,
}

struct Window<'a> {
    room: &'a str,
    user: i64,
    thread: Option<&'a str>,
}

struct Half {
    ids: Vec<String>,
    has_more: bool,
}

fn cursor(text: &str) -> CapabilityResult<i64> {
    text.parse()
        .map_err(|_| CapabilityError::Invalid("not a timeline cursor".into()))
}

fn edges(events: Vec<ChatEvent>, older: bool, newer: bool) -> ChatTimeline {
    let at = |event: Option<&ChatEvent>| event.map(|found| found.cursor.to_string());
    ChatTimeline {
        previous: older.then(|| at(events.first())).flatten(),
        next: newer.then(|| at(events.last())).flatten(),
        events,
    }
}

impl Capabilities {
    async fn half(
        &self,
        window: &Window<'_>,
        backward: bool,
        from: i64,
        limit: i64,
    ) -> CapabilityResult<Half> {
        let sql = match (window.thread, backward) {
            (None, true) => BEFORE,
            (None, false) => AFTER,
            (Some(_), true) => THREAD_BEFORE,
            (Some(_), false) => THREAD_AFTER,
        };
        let query = sqlx::query_scalar(sql)
            .bind(window.room)
            .bind(window.user)
            .bind(from)
            .bind(limit + 1);
        let query = match window.thread {
            Some(root) => query.bind(root),
            None => query,
        };
        let mut ids: Vec<String> = query.fetch_all(&self.db).await?;
        let has_more = ids.len() > usize::try_from(limit).unwrap_or(0);
        ids.truncate(usize::try_from(limit).unwrap_or(0));
        if backward {
            ids.reverse();
        }
        Ok(Half { ids, has_more })
    }

    async fn around(
        &self,
        window: &Window<'_>,
        event: &str,
        limit: i64,
    ) -> CapabilityResult<(Vec<String>, bool, bool)> {
        let chat = self.chat.as_ref().ok_or(CapabilityError::Unavailable)?;
        let found = chat.store.event(window.room, window.user, event).await?;
        let older = self.half(window, true, found.stream_pos, limit / 2).await?;
        let newer = self
            .half(window, false, found.stream_pos - 1, limit - limit / 2)
            .await?;
        let mut ids = older.ids;
        ids.extend(newer.ids);
        Ok((ids, older.has_more, newer.has_more))
    }

    pub async fn chat_timeline(
        &self,
        invocation: &Invocation,
        room: &str,
        thread: Option<&str>,
        position: &ChatPosition,
        limit: u32,
    ) -> CapabilityResult<ChatTimeline> {
        let (user, chat) = self.chatter(invocation).await?;
        if matches!(
            chat.store.view(room, user).await?,
            View::Outside | View::Invited
        ) {
            return Err(CapabilityError::NotFound);
        }
        let window = Window { room, user, thread };
        let limit = i64::from(limit.clamp(1, MOST_EVENTS));
        let (ids, older, newer) = match position {
            ChatPosition::Newest => {
                let half = self.half(&window, true, i64::MAX, limit).await?;
                (half.ids, half.has_more, false)
            }
            ChatPosition::Before(from) => {
                let half = self.half(&window, true, cursor(from)?, limit).await?;
                (half.ids, half.has_more, true)
            }
            ChatPosition::After(from) => {
                let half = self.half(&window, false, cursor(from)?, limit).await?;
                (half.ids, true, half.has_more)
            }
            ChatPosition::Around(event) => self.around(&window, event, limit).await?,
        };
        let events = self.assembled(chat, user, &ids).await?;
        Ok(edges(events, older, newer))
    }

    pub async fn chat_events(
        &self,
        invocation: &Invocation,
        ids: &[String],
    ) -> CapabilityResult<Vec<ChatEvent>> {
        let (user, chat) = self.chatter(invocation).await?;
        if ids.len() > MOST_EVENTS as usize {
            return Err(CapabilityError::Limit("at most 100 events at once".into()));
        }
        self.assembled(chat, user, ids).await
    }

    pub async fn chat_find(
        &self,
        invocation: &Invocation,
        room: Option<&str>,
        needle: &str,
        after: Option<&str>,
        limit: u32,
    ) -> CapabilityResult<ChatTimeline> {
        let (user, chat) = self.chatter(invocation).await?;
        let needle = needle.trim();
        if needle.len() < 2 || needle.len() > 200 {
            return Err(CapabilityError::Invalid(
                "a search has 2 to 200 characters".into(),
            ));
        }
        let pattern = needle
            .replace('\\', "\\\\")
            .replace('%', "\\%")
            .replace('_', "\\_");
        let limit = i64::from(limit.clamp(1, MOST_EVENTS));
        let before = after.map(cursor).transpose()?.unwrap_or(i64::MAX);
        let wanted = (format!("%{pattern}%"), room, before, limit + 1);
        let mut ids = self.matching(SEARCH_RECENT, user, &wanted).await?;
        if ids.len() <= usize::try_from(limit).unwrap_or(0) {
            ids = self.matching(SEARCH, user, &wanted).await?;
        }
        let has_more = ids.len() > usize::try_from(limit).unwrap_or(0);
        ids.truncate(usize::try_from(limit).unwrap_or(0));
        let events = self.assembled(chat, user, &ids).await?;
        let next = has_more
            .then(|| events.last().map(|event| event.cursor.to_string()))
            .flatten();
        Ok(ChatTimeline {
            events,
            previous: None,
            next,
        })
    }

    async fn matching(
        &self,
        query: &'static str,
        user: i64,
        (pattern, room, before, limit): &(String, Option<&str>, i64, i64),
    ) -> CapabilityResult<Vec<String>> {
        let found = sqlx::query_scalar(query)
            .bind(user)
            .bind(pattern)
            .bind(room)
            .bind(before)
            .bind(limit)
            .fetch_all(&self.db)
            .await?;
        Ok(found)
    }
}
