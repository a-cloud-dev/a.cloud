use super::Chat;
use crate::Result;
use crate::secret::unix_now;

const CALLS: &str = include_str!("../../sql/port/chat_calls.sql");
const PARTNERS: &str = include_str!("../../sql/port/chat_call_partners.sql");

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

    pub async fn call_partners(&self, user_id: i64, room_id: &str) -> Result<Vec<i64>> {
        let found = sqlx::query_scalar(PARTNERS)
            .bind(user_id)
            .bind(room_id)
            .fetch_all(&self.db)
            .await?;
        Ok(found)
    }
}
