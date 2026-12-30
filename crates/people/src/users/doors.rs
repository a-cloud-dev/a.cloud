use super::{
    NewUser, PasswordBy, User, UserUpdate, Users, insert, require_an_admin, validate_username,
};
use crate::By;
use crate::guesses;
use crate::line::one_line;
use crate::position::{PositionChange, place};
use crate::sessions::{end_all, end_sign_ins, hold, put_back};
use crate::tokens::EndedAccess;
use acloud_base::passwords::hash_new_password;
use acloud_base::rights::commit_rights;
use acloud_base::{Error, Result};

impl Users {
    pub async fn create(&self, by: &By<'_>, new: NewUser) -> Result<User> {
        self.create_in_groups(by, new, &PositionChange::default(), &[])
            .await
    }

    pub async fn create_in_groups(
        &self,
        by: &By<'_>,
        new: NewUser,
        position: &PositionChange,
        groups: &[i64],
    ) -> Result<User> {
        validate_username(&new.username)?;
        let password = hash_new_password(&self.db, new.password.clone()).await?;
        let mut tx = self.base.begin();
        by.administer(&mut tx).await?;
        let user = insert(self.homes.as_ref(), &mut tx, &new, &password).await?;
        let c = tx.conn().await?;
        place(c, user.id, position).await?;
        if !groups.is_empty() {
            crate::groups::join(c, user.id, groups).await?;
        }
        tx.commit().await?;
        Ok(user)
    }

    pub async fn update(&self, by: &By<'_>, id: i64, update: &UserUpdate) -> Result<User> {
        self.update_with(by, id, update, &PositionChange::default())
            .await
    }

    pub async fn update_with(
        &self,
        by: &By<'_>,
        id: i64,
        update: &UserUpdate,
        position: &PositionChange,
    ) -> Result<User> {
        let (mut tx, _) = by.begin_administering(&self.db).await?;
        place(&mut tx, id, position).await?;
        let email = update
            .email
            .as_deref()
            .map(str::trim)
            .filter(|email| !email.is_empty());
        let user = sqlx::query_as(
            "UPDATE users SET display_name = $2, email = $3, is_admin = $4, is_disabled = $5,
             quota_bytes = $6, email_confirmed = $3::text IS NOT NULL
             AND (email_confirmed OR lower(email) IS DISTINCT FROM lower($3)) WHERE id = $1 AND NOT is_team RETURNING *",
        )
        .bind(id)
        .bind(one_line(&update.display_name))
        .bind(email)
        .bind(update.is_admin)
        .bind(update.is_disabled)
        .bind(update.quota_bytes)
        .fetch_one(&mut *tx)
        .await
        .map_err(|error| Error::from(error).or_exists("email"))?;
        require_an_admin(&mut tx).await?;
        if update.is_disabled {
            end_all(&mut tx, id).await?;
        }
        commit_rights(tx).await?;
        Ok(user)
    }

    pub async fn set_disabled(&self, by: &By<'_>, id: i64, is_disabled: bool) -> Result<()> {
        let (mut tx, _) = by.begin_administering(&self.db).await?;
        let changed =
            sqlx::query("UPDATE users SET is_disabled = $2 WHERE id = $1 AND NOT is_team")
                .bind(id)
                .bind(is_disabled)
                .execute(&mut *tx)
                .await?;
        if changed.rows_affected() == 0 {
            return Err(Error::NotFound);
        }
        require_an_admin(&mut tx).await?;
        if is_disabled {
            end_all(&mut tx, id).await?;
        }
        commit_rights(tx).await?;
        Ok(())
    }

    pub async fn set_admin(&self, id: i64, is_admin: bool) -> Result<User> {
        let system = By::System("single sign-on role");
        let (mut tx, _) = system.begin_administering(&self.db).await?;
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

    pub async fn change_password(
        &self,
        id: i64,
        password: String,
        change: PasswordBy<'_>,
    ) -> Result<EndedAccess> {
        self.change_password_staying(id, password, change, None)
            .await
    }

    pub async fn change_password_staying(
        &self,
        id: i64,
        password: String,
        change: PasswordBy<'_>,
        stays: Option<&str>,
    ) -> Result<EndedAccess> {
        let hash = hash_new_password(&self.db, password).await?;
        let mut tx = match change {
            PasswordBy::Owner { .. } => self.db.begin().await?,
            PasswordBy::Administrator(by) => by.begin_administering(&self.db).await?.0,
        };
        let held = hold(&mut tx, id, stays).await?;
        let changed = sqlx::query("UPDATE users SET password = $2 WHERE id = $1 AND NOT is_team")
            .bind(id)
            .bind(hash)
            .execute(&mut *tx)
            .await?;
        if changed.rows_affected() == 0 {
            return Err(Error::NotFound);
        }
        let ended = match change {
            PasswordBy::Owner { keep_apps: true } => {
                end_sign_ins(&mut tx, id).await?;
                EndedAccess::default()
            }
            PasswordBy::Owner { keep_apps: false } | PasswordBy::Administrator(_) => {
                end_all(&mut tx, id).await?
            }
        };
        put_back(&mut tx, held).await?;
        commit_rights(tx).await?;
        guesses::lift(&self.base, id).await?;
        Ok(ended)
    }
}
