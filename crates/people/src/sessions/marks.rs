use acloud_base::Result;

use super::{IDLE_LIMIT, LoginSessions, TOUCH_EVERY, hash};

impl LoginSessions {
    pub async fn standing(&self, marks: &[String]) -> Result<Vec<String>> {
        let digests: Vec<Vec<u8>> = marks.iter().filter_map(|one| digest_of(one)).collect();
        let found: Vec<Vec<u8>> =
            sqlx::query_scalar("SELECT token_hash FROM login_sessions WHERE token_hash = ANY($1)")
                .bind(digests)
                .fetch_all(&self.db)
                .await?;
        Ok(found.iter().map(|digest| hex_of(digest)).collect())
    }
}

#[must_use]
pub fn mark_of(token: &str) -> String {
    hex_of(&hash(token))
}

#[must_use]
pub fn stays_listed_until(now: i64) -> i64 {
    now + IDLE_LIMIT - TOUCH_EVERY
}

fn hex_of(digest: &[u8]) -> String {
    digest.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn digest_of(mark: &str) -> Option<Vec<u8>> {
    let is_hex = mark.len() == 64 && mark.bytes().all(|byte| byte.is_ascii_hexdigit());
    let pairs = is_hex.then(|| (0..64).step_by(2))?;
    pairs
        .map(|at| u8::from_str_radix(&mark[at..at + 2], 16).ok())
        .collect()
}
