use sqlx::PgPool;

use crate::users::User;
use crate::{Error, Result};

#[derive(Clone, Debug, PartialEq, Eq, sqlx::FromRow)]
pub struct Group {
    pub id: i64,
    pub name: String,
    pub member_count: i64,
}

#[derive(Clone)]
pub struct Groups {
    db: PgPool,
}

impl Groups {
    pub(crate) const fn new(db: PgPool) -> Self {
        Self { db }
    }

    pub async fn list(&self) -> Result<Vec<Group>> {
        Ok(sqlx::query_as(
            "SELECT id, name, (SELECT count(*) FROM group_members WHERE group_id = id) AS member_count
             FROM groups ORDER BY lower(name)",
        )
        .fetch_all(&self.db)
        .await?)
    }

    pub async fn create(&self, name: &str) -> Result<Group> {
        let name = name.trim();
        if name.is_empty() || name.len() > 64 {
            return Err(Error::invalid("name", "use 1 to 64 characters"));
        }
        sqlx::query_as(
            "INSERT INTO groups (name) VALUES ($1) RETURNING id, name, 0::bigint AS member_count",
        )
        .bind(name)
        .fetch_one(&self.db)
        .await
        .map_err(|error| Error::from(error).or_exists(name))
    }

    pub async fn delete(&self, id: i64) -> Result<()> {
        let deleted = sqlx::query("DELETE FROM groups WHERE id = $1")
            .bind(id)
            .execute(&self.db)
            .await?;
        if deleted.rows_affected() == 0 {
            return Err(Error::NotFound);
        }
        Ok(())
    }

    pub async fn members(&self, id: i64) -> Result<Vec<User>> {
        Ok(sqlx::query_as(
            "SELECT users.* FROM users JOIN group_members ON user_id = id
             WHERE group_id = $1 ORDER BY lower(display_name)",
        )
        .bind(id)
        .fetch_all(&self.db)
        .await?)
    }

    pub async fn set_members(&self, id: i64, user_ids: &[i64]) -> Result<()> {
        let mut tx = self.db.begin().await?;
        sqlx::query_scalar::<_, i64>("SELECT id FROM groups WHERE id = $1 FOR UPDATE")
            .bind(id)
            .fetch_one(&mut *tx)
            .await?;
        sqlx::query("DELETE FROM group_members WHERE group_id = $1 AND NOT (user_id = ANY($2))")
            .bind(id)
            .bind(user_ids)
            .execute(&mut *tx)
            .await?;
        sqlx::query(
            "INSERT INTO group_members (group_id, user_id)
             SELECT groups.id, users.id FROM groups, users
             WHERE groups.id = $1 AND users.id = ANY($2) ON CONFLICT DO NOTHING",
        )
        .bind(id)
        .bind(user_ids)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(())
    }

    pub async fn of_user(&self, user_id: i64) -> Result<Vec<Group>> {
        Ok(sqlx::query_as(
            "SELECT id, name, (SELECT count(*) FROM group_members WHERE group_id = groups.id) AS member_count
             FROM groups WHERE id IN (SELECT group_id FROM group_members WHERE user_id = $1)
             ORDER BY lower(name)",
        )
        .bind(user_id)
        .fetch_all(&self.db)
        .await?)
    }

    pub async fn set_for_user(&self, user_id: i64, group_ids: &[i64]) -> Result<()> {
        let mut tx = self.db.begin().await?;
        sqlx::query_scalar::<_, i64>(
            "SELECT id FROM users WHERE id = $1 AND NOT is_team FOR UPDATE",
        )
        .bind(user_id)
        .fetch_one(&mut *tx)
        .await?;
        sqlx::query("DELETE FROM group_members WHERE user_id = $1 AND NOT (group_id = ANY($2))")
            .bind(user_id)
            .bind(group_ids)
            .execute(&mut *tx)
            .await?;
        sqlx::query(
            "INSERT INTO group_members (group_id, user_id)
             SELECT id, $1 FROM groups WHERE id = ANY($2) ON CONFLICT DO NOTHING",
        )
        .bind(user_id)
        .bind(group_ids)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(())
    }
}
