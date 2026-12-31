use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use sqlx::{PgConnection, PgPool};

use crate::Result;

const MICROS: &str = "SELECT (extract(epoch FROM clock_timestamp()) * 1000000)::bigint";
const SECONDS: &str = "SELECT floor(extract(epoch FROM now()))::bigint";
const GOOD_FOR: Duration = Duration::from_secs(30);

pub async fn seconds(c: &mut PgConnection) -> Result<i64> {
    Ok(sqlx::query_scalar(SECONDS).fetch_one(c).await?)
}

#[derive(Clone, Copy, Debug)]
struct Seen {
    asked: Instant,
    micros: i64,
}

impl Seen {
    fn by_now(self) -> i64 {
        let since = i64::try_from(self.asked.elapsed().as_micros()).unwrap_or(i64::MAX);
        self.micros.saturating_add(since)
    }
}

#[derive(Clone)]
pub struct DatabaseClock {
    db: PgPool,
    seen: Arc<Mutex<Option<Seen>>>,
}

impl DatabaseClock {
    pub fn new(db: PgPool) -> Self {
        Self {
            db,
            seen: Arc::default(),
        }
    }

    pub async fn micros(&self) -> Result<i64> {
        let seen = *self.seen.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(seen) = seen.filter(|seen| seen.asked.elapsed() < GOOD_FOR) {
            return Ok(seen.by_now());
        }
        let asked = Instant::now();
        let answered = sqlx::query_scalar(MICROS).fetch_one(&self.db).await;
        let micros = match (answered, seen) {
            (Ok(micros), _) => micros,
            (Err(_), Some(seen)) => return Ok(seen.by_now()),
            (Err(error), None) => return Err(error.into()),
        };
        let seen = Seen { asked, micros };
        *self.seen.lock().unwrap_or_else(PoisonError::into_inner) = Some(seen);
        Ok(seen.by_now())
    }
}
