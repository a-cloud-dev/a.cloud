use acloud_base::Result;
use acloud_base::secret::unix_now;

use super::{LoginSessions, hash};

const REMEMBERED_FOR: i64 = 400 * 86_400;

impl LoginSessions {
    pub async fn ended(&self, marks: &[String]) -> Result<Vec<String>> {
        let digests: Vec<Vec<u8>> = marks.iter().filter_map(|one| digest_of(one)).collect();
        let found: Vec<Vec<u8>> = sqlx::query_scalar(
            "SELECT e.token_hash FROM ended_sign_ins e WHERE e.token_hash = ANY($1)
               AND (e.is_by_the_person OR NOT EXISTS (SELECT FROM users u WHERE u.id = e.user_id))",
        )
        .bind(digests)
        .fetch_all(&self.db)
        .await?;
        Ok(found.iter().map(|digest| hex_of(digest)).collect())
    }

    pub async fn prune_ended(&self) -> Result<u64> {
        let removed = sqlx::query("DELETE FROM ended_sign_ins WHERE ended_at < $1")
            .bind(unix_now() - REMEMBERED_FOR)
            .execute(&self.db)
            .await?;
        Ok(removed.rows_affected())
    }
}

#[must_use]
pub fn mark_of(token: &str) -> String {
    hex_of(&hash(token))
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
