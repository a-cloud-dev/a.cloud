use super::{User, Users};
use crate::By;
use acloud_base::{Error, Result};

impl User {
    pub fn confirmed_email(&self) -> Option<&str> {
        self.email
            .as_deref()
            .filter(|email| self.email_confirmed && !email.is_empty())
    }
}

impl Users {
    pub async fn confirm_email(&self, by: &By<'_>, id: i64) -> Result<()> {
        let (mut tx, _) = by.begin_administering(&self.db).await?;
        let changed = sqlx::query(
            "UPDATE users SET email_confirmed = TRUE WHERE id = $1 AND email IS NOT NULL AND NOT is_team",
        )
        .bind(id)
        .execute(&mut *tx)
        .await
        .map_err(|error| Error::from(error).or_exists("email"))?;
        if changed.rows_affected() == 0 {
            return Err(Error::NotFound);
        }
        tx.commit().await?;
        Ok(())
    }

    pub async fn confirm_verified_email(&self, id: i64, verified: &str) -> Result<bool> {
        let changed = sqlx::query(
            "UPDATE users u SET email_confirmed = TRUE
             WHERE u.id = $1 AND NOT u.email_confirmed AND lower(u.email) = lower($2) AND NOT EXISTS
             (SELECT FROM users o WHERE o.id <> u.id AND o.email_confirmed AND lower(o.email) = lower($2))",
        )
        .bind(id)
        .bind(verified)
        .execute(&self.db)
        .await?;
        Ok(changed.rows_affected() > 0)
    }
}
