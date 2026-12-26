use acloud_base::Result;
use acloud_base::rights::commit_rights;

use super::{User, Users, lock_admin_set, require_an_admin};

impl Users {
    pub async fn set_admin(&self, id: i64, is_admin: bool) -> Result<User> {
        let mut tx = self.db.begin().await?;
        lock_admin_set(&mut tx).await?;
        let user = sqlx::query_as(
            "UPDATE users SET is_admin = $2 WHERE id = $1 AND NOT is_team RETURNING *",
        )
        .bind(id)
        .bind(is_admin)
        .fetch_one(&mut *tx)
        .await?;
        require_an_admin(&mut tx).await?;
        commit_rights(tx).await?;
        Ok(user)
    }
}
