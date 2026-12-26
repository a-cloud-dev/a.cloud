use super::{NewUser, User, Users};
use crate::By;
use acloud_base::secret::{digest, random_token, unix_now};
use acloud_base::{Error, Result};

const TOKEN_LENGTH: usize = 40;
const MAX_VALID_DAYS: i64 = 30;
const SECONDS_PER_DAY: i64 = 86_400;

#[derive(Clone, Debug)]
pub struct NewInvitation {
    pub email: String,
    pub display_name: String,
    pub group_ids: Vec<i64>,
    pub quota_bytes: Option<i64>,
    pub valid_days: i64,
}

#[derive(Clone, Debug, PartialEq, Eq, sqlx::FromRow)]
pub struct Invitation {
    pub id: i64,
    pub email: String,
    pub display_name: String,
    pub group_ids: Vec<i64>,
    pub quota_bytes: Option<i64>,
    pub created_at: i64,
    pub expires_at: i64,
}

impl Users {
    pub async fn invite(
        &self,
        by: &By<'_>,
        actor: i64,
        new: &NewInvitation,
    ) -> Result<(Invitation, String)> {
        let email = new.email.trim();
        if email.is_empty() || !email.contains('@') || email.len() > 254 {
            return Err(Error::invalid("email", "enter an email address"));
        }
        if !(1..=MAX_VALID_DAYS).contains(&new.valid_days) {
            return Err(Error::invalid("validDays", "use 1 to 30 days"));
        }
        let (mut tx, _) = by.begin_administering(&self.db).await?;
        let taken: bool = sqlx::query_scalar("SELECT EXISTS (SELECT FROM users WHERE email_confirmed AND lower(email) = lower($1) AND deleted_at IS NULL)")
            .bind(email)
            .fetch_one(&mut *tx)
            .await?;
        if taken {
            return Err(Error::AlreadyExists(email.to_owned()));
        }
        let token = random_token(TOKEN_LENGTH);
        let now = unix_now();
        let invitation = sqlx::query_as(
            "INSERT INTO user_invitations (token_hash, email, display_name, group_ids, quota_bytes, created_by, created_at, expires_at)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
             RETURNING id, email, display_name, group_ids, quota_bytes, created_at, expires_at",
        )
        .bind(digest(&token).as_slice())
        .bind(email)
        .bind(new.display_name.trim())
        .bind(&new.group_ids)
        .bind(new.quota_bytes)
        .bind(actor)
        .bind(now)
        .bind(now + new.valid_days * SECONDS_PER_DAY)
        .fetch_one(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok((invitation, token))
    }

    pub async fn pending_invitations(&self) -> Result<Vec<Invitation>> {
        Ok(sqlx::query_as(
            "SELECT id, email, display_name, group_ids, quota_bytes, created_at, expires_at
             FROM user_invitations WHERE used_at IS NULL AND revoked_at IS NULL AND expires_at > $1
             ORDER BY created_at DESC, id DESC",
        )
        .bind(unix_now())
        .fetch_all(&self.db)
        .await?)
    }

    pub async fn revoke_invitation(&self, by: &By<'_>, id: i64) -> Result<()> {
        let (mut tx, _) = by.begin_administering(&self.db).await?;
        let revoked = sqlx::query(
            "UPDATE user_invitations SET revoked_at = $2 WHERE id = $1 AND used_at IS NULL AND revoked_at IS NULL",
        )
        .bind(id)
        .bind(unix_now())
        .execute(&mut *tx)
        .await?;
        if revoked.rows_affected() == 0 {
            return Err(Error::NotFound);
        }
        tx.commit().await?;
        Ok(())
    }

    pub async fn open_invitation(&self, token: &str) -> Result<Invitation> {
        sqlx::query_as(
            "SELECT id, email, display_name, group_ids, quota_bytes, created_at, expires_at
             FROM user_invitations
             WHERE token_hash = $1 AND used_at IS NULL AND revoked_at IS NULL AND expires_at > $2",
        )
        .bind(digest(token).as_slice())
        .bind(unix_now())
        .fetch_optional(&self.db)
        .await?
        .ok_or(Error::NotFound)
    }

    pub async fn accept_invitation(
        &self,
        token: &str,
        username: &str,
        password: &str,
    ) -> Result<User> {
        super::validate_username(username)?;
        let hashed = acloud_base::passwords::hash_password(password.to_owned()).await?;
        let mut tx = self.db.begin().await?;
        let invitation: Invitation = sqlx::query_as(
            "UPDATE user_invitations SET used_at = $2
             WHERE token_hash = $1 AND used_at IS NULL AND revoked_at IS NULL AND expires_at > $2
             RETURNING id, email, display_name, group_ids, quota_bytes, created_at, expires_at",
        )
        .bind(digest(token).as_slice())
        .bind(unix_now())
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(Error::NotFound)?;
        let new = NewUser {
            username: username.to_owned(),
            display_name: invitation.display_name.clone(),
            email: Some(invitation.email.clone()),
            password: String::new(),
            is_admin: false,
            quota_bytes: invitation.quota_bytes,
        };
        let user = super::insert(self.homes.as_ref(), &mut tx, &new, &hashed)
            .await
            .map_err(|error| {
                if error.is_unique_violation() {
                    Error::AlreadyExists(username.to_owned())
                } else {
                    error
                }
            })?;
        sqlx::query("INSERT INTO group_members (group_id, user_id) SELECT id, $1 FROM groups WHERE id = ANY($2)")
            .bind(user.id)
            .bind(&invitation.group_ids)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok(user)
    }
}
