use sqlx::FromRow;

use super::Chat;
use super::event::{EVENT_COLUMNS, Membership, StoredEvent};
use crate::{Error, Result};

const MAX_PAGE: i64 = 1000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    Forward,
    Backward,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Timeline {
    pub events: Vec<StoredEvent>,
    pub has_more: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum View {
    Joined,
    Left { until: i64 },
    Invited,
    Outside,
}

#[derive(Clone, Debug, PartialEq, Eq, FromRow)]
pub struct RoomListItem {
    pub room_id: String,
    pub kind: String,
    pub membership: String,
    pub membership_event_id: String,
    pub membership_pos: i64,
    pub latest_pos: i64,
}

pub type ChangedRoom = RoomListItem;

const ROOM_LIST: &str = "SELECT m.room_id, r.kind, m.membership, m.event_id AS membership_event_id, \
     m.stream_pos AS membership_pos, \
     CASE WHEN m.membership = 'join' THEN r.last_stream_pos ELSE m.stream_pos END AS latest_pos \
     FROM chat_memberships m JOIN chat_rooms r ON r.room_id = m.room_id";

const FORWARD: &str = "JOIN chat_visibility_spans s ON s.room_id = e.room_id AND s.user_id = $2 \
     AND e.stream_pos >= s.from_pos AND (s.to_pos IS NULL OR e.stream_pos <= s.to_pos) \
     WHERE e.room_id = $1 AND e.stream_pos > $3 AND e.stream_pos <= $4 \
     ORDER BY e.stream_pos ASC LIMIT $5";

const BACKWARD: &str = "JOIN chat_visibility_spans s ON s.room_id = e.room_id AND s.user_id = $2 \
     AND e.stream_pos >= s.from_pos AND (s.to_pos IS NULL OR e.stream_pos <= s.to_pos) \
     WHERE e.room_id = $1 AND e.stream_pos < $3 AND e.stream_pos > $4 \
     ORDER BY e.stream_pos DESC LIMIT $5";

impl Chat {
    pub async fn max_stream_pos(&self) -> Result<i64> {
        Ok(sqlx::query_scalar(
            "SELECT COALESCE((SELECT pos FROM chat_streams WHERE name = 'events'), 0)",
        )
        .fetch_one(&self.db)
        .await?)
    }

    pub async fn view(&self, room_id: &str, user_id: i64) -> Result<View> {
        let found: Option<(String, Option<i64>)> = sqlx::query_as(
            "SELECT m.membership, (SELECT max(s.to_pos) FROM chat_visibility_spans s \
             WHERE s.room_id = m.room_id AND s.user_id = m.user_id) \
             FROM chat_memberships m WHERE m.room_id = $1 AND m.user_id = $2",
        )
        .bind(room_id)
        .bind(user_id)
        .fetch_optional(&self.db)
        .await?;
        Ok(match found {
            Some((membership, _)) if membership == "join" => View::Joined,
            Some((membership, _)) if membership == "invite" => View::Invited,
            Some((membership, Some(until))) if membership == "leave" || membership == "ban" => {
                View::Left { until }
            }
            _ => View::Outside,
        })
    }

    pub async fn timeline(
        &self,
        room_id: &str,
        user_id: i64,
        direction: Direction,
        from: Option<i64>,
        to: Option<i64>,
        limit: i64,
    ) -> Result<Timeline> {
        let limit = limit.clamp(1, MAX_PAGE);
        let (tail, start, end) = match direction {
            Direction::Forward => (FORWARD, from.unwrap_or(0), to.unwrap_or(i64::MAX)),
            Direction::Backward => (BACKWARD, from.unwrap_or(i64::MAX), to.unwrap_or(0)),
        };
        let mut events: Vec<StoredEvent> =
            sqlx::query_as(&format!("SELECT {EVENT_COLUMNS} FROM chat_events e {tail}"))
                .bind(room_id)
                .bind(user_id)
                .bind(start)
                .bind(end)
                .bind(limit + 1)
                .fetch_all(&self.db)
                .await?;
        let has_more = i64::try_from(events.len()).is_ok_and(|found| found > limit);
        events.truncate(usize::try_from(limit).unwrap_or(usize::MAX));
        Ok(Timeline { events, has_more })
    }

    pub async fn event(&self, room_id: &str, user_id: i64, event_id: &str) -> Result<StoredEvent> {
        sqlx::query_as(&format!(
            "SELECT {EVENT_COLUMNS} FROM chat_events e \
             JOIN chat_visibility_spans s ON s.room_id = e.room_id AND s.user_id = $2 \
             AND e.stream_pos >= s.from_pos AND (s.to_pos IS NULL OR e.stream_pos <= s.to_pos) \
             WHERE e.room_id = $1 AND e.event_id = $3"
        ))
        .bind(room_id)
        .bind(user_id)
        .bind(event_id)
        .fetch_one(&self.db)
        .await
        .map_err(|error| match error {
            sqlx::Error::RowNotFound => Error::NotFound,
            other => other.into(),
        })
    }

    pub async fn rooms_of_user(
        &self,
        user_id: i64,
        membership: Option<Membership>,
        limit: i64,
        offset: i64,
    ) -> Result<Vec<RoomListItem>> {
        Ok(sqlx::query_as(&format!(
            "{ROOM_LIST} WHERE m.user_id = $1 AND ($2::text IS NULL OR m.membership = $2) \
             ORDER BY latest_pos DESC, m.room_id LIMIT $3 OFFSET $4"
        ))
        .bind(user_id)
        .bind(membership.map(Membership::as_str))
        .bind(limit.clamp(1, MAX_PAGE))
        .bind(offset.max(0))
        .fetch_all(&self.db)
        .await?)
    }

    pub async fn rooms_changed_since(&self, user_id: i64, since: i64) -> Result<Vec<ChangedRoom>> {
        Ok(sqlx::query_as(&format!(
            "{ROOM_LIST} WHERE m.user_id = $1 AND \
             ((m.membership = 'join' AND r.last_stream_pos > $2) \
              OR (m.membership <> 'join' AND m.stream_pos > $2)) \
             ORDER BY latest_pos DESC, m.room_id"
        ))
        .bind(user_id)
        .bind(since)
        .fetch_all(&self.db)
        .await?)
    }

    pub async fn shares_room(&self, user_id: i64, other_id: i64) -> Result<bool> {
        Ok(sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM chat_memberships a JOIN chat_memberships b \
             ON b.room_id = a.room_id AND b.membership = 'join' \
             WHERE a.user_id = $1 AND a.membership = 'join' AND b.user_id = $2)",
        )
        .bind(user_id)
        .bind(other_id)
        .fetch_one(&self.db)
        .await?)
    }
}

impl Chat {}

impl Chat {}
