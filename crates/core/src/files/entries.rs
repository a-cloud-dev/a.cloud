use std::collections::HashSet;

use super::{Files, Permissions};
use crate::Result;
use crate::secret::unix_now;

const HELD: &str = "SELECT id, CASE WHEN owner_id = $1 THEN 31 ELSE share_bits($1, id, $3) END
    FROM nodes WHERE id = ANY($2)";

impl Files {
    pub(crate) async fn unreadable(&self, user_id: i64, nodes: &[i64]) -> Result<HashSet<i64>> {
        if nodes.is_empty() {
            return Ok(HashSet::new());
        }
        let lens = self.iam.file_lens(user_id).await?;
        if lens.is_plain() {
            return Ok(HashSet::new());
        }
        let held: Vec<(i64, i32)> = sqlx::query_as(HELD)
            .bind(user_id)
            .bind(nodes)
            .bind(unix_now())
            .fetch_all(&self.db)
            .await?;
        Ok(held
            .into_iter()
            .filter(|(_, bits)| {
                !Permissions::from_bits(lens.effective(*bits)).allows(Permissions::READ)
            })
            .map(|(node, _)| node)
            .collect())
    }
}
