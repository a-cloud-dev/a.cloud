use super::{
    LiveRooms, MAX_MEMBERS, MAX_OF_PERSON, MAX_OF_PERSON_IN_ROOM, MAX_OF_STREAM,
    MAX_PRESENCE_BYTES, MAX_SIGNAL_BYTES, Room, RoomEvent,
};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use sqlx::PgConnection;

use acloud_base::secret::{random_token, unix_now};
use acloud_base::{Error, Result};

const GONE_AFTER_SECONDS: i64 = 45;
const LAST_WORDS_WITHIN_SECONDS: i64 = 10;

const EXPIRE: &str = "WITH expired AS (
    DELETE FROM plugin_live_members WHERE seen_at < $1 OR left_at < $2 RETURNING *)
    SELECT member, tenant, plugin_id, kind, resource_id FROM expired WHERE left_at IS NULL";
const JOIN: &str = "INSERT INTO plugin_live_members
    (member, stream, tenant, plugin_id, kind, resource_id, person, digest, seen_at)
    VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)";
const ONE_AT_A_TIME: &str = "SELECT pg_advisory_xact_lock(hashtextextended($1, 0))";
const TAKEN: &str = "SELECT
    (SELECT count(*) FROM plugin_live_members
      WHERE person = $1 AND seen_at >= $7 AND left_at IS NULL),
    (SELECT count(*) FROM plugin_live_members
      WHERE stream = $2 AND seen_at >= $7 AND left_at IS NULL),
    count(*), count(*) FILTER (WHERE person = $1)
    FROM plugin_live_members WHERE tenant = $3 AND plugin_id = $4
      AND kind = $5 AND resource_id = $6 AND seen_at >= $7 AND left_at IS NULL";
const LEAVE: &str = "DELETE FROM plugin_live_members WHERE member = $1 AND person = $2
    RETURNING member, tenant, plugin_id, kind, resource_id";
const BREAK_OFF: &str = "UPDATE plugin_live_members SET left_at = $2
    WHERE stream = $1 AND left_at IS NULL
    RETURNING member, tenant, plugin_id, kind, resource_id";
const SEEN: &str = "UPDATE plugin_live_members SET seen_at = $2
    WHERE member = $1 AND left_at IS NULL";
const PRESENCE: &str = "UPDATE plugin_live_members SET state = $6, seen_at = $7
    WHERE tenant = $1 AND plugin_id = $2 AND kind = $3 AND resource_id = $4 AND member = $5
      AND left_at IS NULL";
const ROSTER: &str = "SELECT m.member, m.stream, m.person, m.digest, m.state,
    coalesce(nullif(u.display_name, ''), u.username) AS name
    FROM plugin_live_members m JOIN users u ON u.id = m.person
    WHERE m.tenant = $1 AND m.plugin_id = $2 AND m.kind = $3 AND m.resource_id = $4
      AND m.left_at IS NULL
    ORDER BY m.member";
const MEMBER: &str = "SELECT person, digest, tenant, plugin_id, kind, resource_id
    FROM plugin_live_members WHERE member = $1 AND (left_at IS NULL OR left_at >= $2)";

#[derive(Clone, Debug, PartialEq, Eq, sqlx::FromRow)]
pub struct LiveMember {
    pub member: String,
    pub stream: String,
    pub person: i64,
    pub digest: String,
    pub state: Option<String>,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Membership {
    pub person: i64,
    pub digest: String,
    pub room: Room,
}

type Left = (String, String, String, String, String);

fn room_of([tenant, plugin, kind, id]: [String; 4]) -> Room {
    Room {
        tenant,
        plugin,
        kind,
        id,
    }
}

async fn require_seat(
    tx: &mut PgConnection,
    room: &Room,
    (stream, person): (&str, i64),
) -> Result<()> {
    let Room {
        tenant,
        plugin,
        kind,
        id,
    } = room;
    let of_person = format!("live person {person}");
    let of_room = format!("live room {tenant}/{plugin}/{kind}/{id}");
    for turn in [of_person, of_room] {
        sqlx::query(ONE_AT_A_TIME)
            .bind(turn)
            .execute(&mut *tx)
            .await?;
    }
    let (by_person, in_stream, in_room, own): (i64, i64, i64, i64) = sqlx::query_as(TAKEN)
        .bind(person)
        .bind(stream)
        .bind(tenant)
        .bind(plugin)
        .bind(kind)
        .bind(id)
        .bind(unix_now() - GONE_AFTER_SECONDS)
        .fetch_one(tx)
        .await?;
    let is_full = by_person >= MAX_OF_PERSON
        || in_stream >= MAX_OF_STREAM
        || in_room >= MAX_MEMBERS
        || own >= MAX_OF_PERSON_IN_ROOM;
    if is_full {
        return Err(Error::RoomsFull);
    }
    Ok(())
}

impl LiveRooms {
    pub async fn join(
        &self,
        room: &Room,
        stream: &str,
        person: i64,
        digest: &str,
    ) -> Result<String> {
        self.expire().await?;
        let member = random_token(16);
        let mut tx = self.db.begin().await?;
        require_seat(&mut tx, room, (stream, person)).await?;
        sqlx::query(JOIN)
            .bind(&member)
            .bind(stream)
            .bind(&room.tenant)
            .bind(&room.plugin)
            .bind(&room.kind)
            .bind(&room.id)
            .bind(person)
            .bind(digest)
            .bind(unix_now())
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        self.announce(room, RoomEvent::Presence).await?;
        Ok(member)
    }

    pub async fn leave(&self, member: &str, person: i64) -> Result<()> {
        let left: Vec<Left> = sqlx::query_as(LEAVE)
            .bind(member)
            .bind(person)
            .fetch_all(&self.db)
            .await?;
        self.gone(left).await
    }

    pub async fn drop_stream(&self, stream: &str) -> Result<()> {
        let left: Vec<Left> = sqlx::query_as(BREAK_OFF)
            .bind(stream)
            .bind(unix_now())
            .fetch_all(&self.db)
            .await?;
        self.gone(left).await
    }

    pub async fn expire(&self) -> Result<()> {
        let left: Vec<Left> = sqlx::query_as(EXPIRE)
            .bind(unix_now() - GONE_AFTER_SECONDS)
            .bind(unix_now() - LAST_WORDS_WITHIN_SECONDS)
            .fetch_all(&self.db)
            .await?;
        self.gone(left).await
    }

    async fn gone(&self, left: Vec<Left>) -> Result<()> {
        for (member, tenant, plugin, kind, id) in left {
            let room = room_of([tenant, plugin, kind, id]);
            self.announce(&room, RoomEvent::Left { member }).await?;
        }
        Ok(())
    }

    pub async fn seen(&self, member: &str) -> Result<bool> {
        let done = sqlx::query(SEEN)
            .bind(member)
            .bind(unix_now())
            .execute(&self.db)
            .await?;
        Ok(done.rows_affected() > 0)
    }

    pub async fn presence(&self, room: &Room, member: &str, state: &str) -> Result<bool> {
        if state.len() > MAX_PRESENCE_BYTES {
            return Err(Error::invalid("presence", "too_large"));
        }
        let done = sqlx::query(PRESENCE)
            .bind(&room.tenant)
            .bind(&room.plugin)
            .bind(&room.kind)
            .bind(&room.id)
            .bind(member)
            .bind(state)
            .bind(unix_now())
            .execute(&self.db)
            .await?;
        if done.rows_affected() == 0 {
            return Ok(false);
        }
        self.announce(room, RoomEvent::Presence).await?;
        Ok(true)
    }

    pub async fn signal(&self, room: &Room, from: &str, data: &str) -> Result<()> {
        if data.len() > MAX_SIGNAL_BYTES {
            return Err(Error::invalid("signal", "too_large"));
        }
        let event = RoomEvent::Signal {
            from: from.to_owned(),
            data: STANDARD.encode(data),
        };
        self.announce(room, event).await
    }

    pub async fn roster(&self, room: &Room) -> Result<Vec<LiveMember>> {
        Ok(sqlx::query_as(ROSTER)
            .bind(&room.tenant)
            .bind(&room.plugin)
            .bind(&room.kind)
            .bind(&room.id)
            .fetch_all(&self.db)
            .await?)
    }

    pub async fn member(&self, member: &str) -> Result<Option<Membership>> {
        self.seat(member, i64::MAX).await
    }

    pub async fn writer(&self, member: &str) -> Result<Option<Membership>> {
        self.seat(member, unix_now() - LAST_WORDS_WITHIN_SECONDS)
            .await
    }

    async fn seat(&self, member: &str, left_since: i64) -> Result<Option<Membership>> {
        let found: Option<(i64, String, String, String, String, String)> = sqlx::query_as(MEMBER)
            .bind(member)
            .bind(left_since)
            .fetch_optional(&self.db)
            .await?;
        Ok(
            found.map(|(person, digest, tenant, plugin, kind, id)| Membership {
                person,
                digest,
                room: room_of([tenant, plugin, kind, id]),
            }),
        )
    }
}
