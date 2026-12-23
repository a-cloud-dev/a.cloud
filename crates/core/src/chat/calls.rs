use super::Chat;
use crate::Result;
use crate::secret::{digest, random_token, unix_now};

const TICKET_LENGTH: usize = 32;
const TICKET_SECONDS: i64 = 60;
const CALLS: &str = include_str!("../../sql/port/chat_calls.sql");

#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
pub struct CallSeat {
    pub room_id: String,
    pub state_key: String,
    pub sender: String,
    pub device: String,
}

impl Chat {
    pub async fn call_seats(&self, user_id: i64, rooms: &[String]) -> Result<Vec<CallSeat>> {
        let found = sqlx::query_as(CALLS)
            .bind(rooms)
            .bind(user_id)
            .bind(unix_now().saturating_mul(1000))
            .fetch_all(&self.db)
            .await?;
        Ok(found)
    }

    pub async fn issue_call_ticket(&self, user_id: i64, room_id: &str) -> Result<(String, i64)> {
        let ticket = random_token(TICKET_LENGTH);
        let now = unix_now();
        sqlx::query("DELETE FROM chat_call_tickets WHERE expires_at <= $1")
            .bind(now)
            .execute(&self.db)
            .await?;
        sqlx::query(
            "INSERT INTO chat_call_tickets (token_hash, user_id, room_id, expires_at) \
             VALUES ($1, $2, $3, $4)",
        )
        .bind(digest(&ticket).as_slice())
        .bind(user_id)
        .bind(room_id)
        .bind(now + TICKET_SECONDS)
        .execute(&self.db)
        .await?;
        Ok((ticket, now + TICKET_SECONDS))
    }

    pub async fn redeem_call_ticket(&self, user_id: i64, ticket: &str) -> Result<Option<String>> {
        let room = sqlx::query_scalar(
            "DELETE FROM chat_call_tickets \
             WHERE token_hash = $1 AND user_id = $2 AND expires_at > $3 RETURNING room_id",
        )
        .bind(digest(ticket).as_slice())
        .bind(user_id)
        .bind(unix_now())
        .fetch_optional(&self.db)
        .await?;
        Ok(room)
    }
}
