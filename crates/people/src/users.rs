use sqlx::{PgConnection, PgExecutor, PgPool};

mod address;
mod csv;
pub mod deletion;
pub mod expiry;
mod filter;
pub mod import;
pub mod invitations;
mod login;
mod team_accounts;

pub use filter::UserFilter;
pub use team_accounts::{
    add_team_account, remove_team_account, rename_team_account, set_team_quota,
};

use std::sync::Arc;

use crate::Homes;
use crate::sessions::{end_all, end_sign_ins};
use crate::tokens::EndedAccess;
use acloud_base::passwords::hash_password;
pub use acloud_base::passwords::{MIN_PASSWORD_LENGTH, minimum_length as minimum_password_length};
use acloud_base::rights::commit_rights;
use acloud_base::secret::unix_now;
use acloud_base::{Db, Error, Result, Tx};

const FIRST_ADMIN_LOCK: i64 = -1;
const ADMIN_SET_LOCK: i64 = -2;
pub use crate::NO_PASSWORD;

#[derive(Clone, Debug, PartialEq, Eq, sqlx::FromRow)]
pub struct User {
    pub id: i64,
    pub username: String,
    pub display_name: String,
    pub email: Option<String>,
    pub email_confirmed: bool,
    pub is_admin: bool,
    pub is_disabled: bool,
    pub quota_bytes: Option<i64>,
    pub created_at: i64,
    pub start_page: String,
}

#[derive(Clone, Debug)]
pub struct NewUser {
    pub username: String,
    pub display_name: String,
    pub email: Option<String>,
    pub password: String,
    pub is_admin: bool,
    pub quota_bytes: Option<i64>,
}

#[derive(Clone, Debug)]
pub struct UserUpdate {
    pub display_name: String,
    pub email: Option<String>,
    pub is_admin: bool,
    pub is_disabled: bool,
    pub quota_bytes: Option<i64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, sqlx::FromRow)]
pub struct Totals {
    pub users: i64,
    pub files: i64,
    pub stored_bytes: i64,
    pub admins: i64,
    pub groups: i64,
    pub team_folders: i64,
    pub sessions: i64,
    pub providers: i64,
    pub events_today: i64,
    pub failures_today: i64,
}

#[derive(Clone, sqlx::FromRow)]
pub struct Credentials {
    #[sqlx(flatten)]
    pub user: User,
    pub password: String,
    pub remember_token: Option<String>,
}

impl std::fmt::Debug for Credentials {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Credentials")
            .field("user", &self.user)
            .field("password", &"[redacted]")
            .field(
                "remember_token",
                &self.remember_token.as_ref().map(|_| "[redacted]"),
            )
            .finish()
    }
}

async fn has_users(db: impl PgExecutor<'_>) -> Result<bool> {
    Ok(sqlx::query_scalar("SELECT EXISTS (SELECT FROM users)")
        .fetch_one(db)
        .await?)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PasswordBy {
    Owner { keep_apps: bool },
    Administrator,
}

#[derive(Clone)]
pub struct Users {
    db: PgPool,
    base: Db,
    homes: Arc<dyn Homes>,
}

impl Users {
    pub fn new(db: PgPool, base: Db, homes: Arc<dyn Homes>) -> Self {
        Self { db, base, homes }
    }

    pub fn homes(&self) -> &dyn Homes {
        self.homes.as_ref()
    }

    pub(crate) const fn base(&self) -> &Db {
        &self.base
    }

    pub async fn create(&self, new: NewUser) -> Result<User> {
        validate_username(&new.username)?;
        let password = hash_password(new.password.clone()).await?;
        let mut tx = self.base.begin();
        let user = insert(self.homes.as_ref(), &mut tx, &new, &password).await?;
        tx.commit().await?;
        Ok(user)
    }

    pub async fn create_first_admin(&self, new: NewUser) -> Result<User> {
        validate_username(&new.username)?;
        if has_users(&self.db).await? {
            return Err(Error::Forbidden);
        }
        let password = hash_password(new.password.clone()).await?;
        let mut tx = self.base.begin();
        let c = tx.conn().await?;
        sqlx::query("SELECT pg_advisory_xact_lock($1)")
            .bind(FIRST_ADMIN_LOCK)
            .execute(&mut *c)
            .await?;
        if has_users(c).await? {
            return Err(Error::Forbidden);
        }
        let admin = NewUser {
            is_admin: true,
            ..new
        };
        let user = insert(self.homes.as_ref(), &mut tx, &admin, &password).await?;
        tx.commit().await?;
        Ok(user)
    }

    pub async fn count(&self) -> Result<i64> {
        Ok(
            sqlx::query_scalar("SELECT count(*) FROM users WHERE NOT is_team")
                .fetch_one(&self.db)
                .await?,
        )
    }

    pub async fn find(&self, id: i64) -> Result<User> {
        Ok(sqlx::query_as("SELECT * FROM users WHERE id = $1")
            .bind(id)
            .fetch_one(&self.db)
            .await?)
    }

    pub async fn credentials(&self, id: i64) -> Result<Credentials> {
        Ok(
            sqlx::query_as("SELECT * FROM users WHERE id = $1 AND NOT is_disabled")
                .bind(id)
                .fetch_one(&self.db)
                .await?,
        )
    }

    pub async fn set_password_hash(&self, id: i64, old_hash: &str, new_hash: &str) -> Result<bool> {
        let changed = sqlx::query("UPDATE users SET password = $3 WHERE id = $1 AND password = $2")
            .bind(id)
            .bind(old_hash)
            .bind(new_hash)
            .execute(&self.db)
            .await?;
        Ok(changed.rows_affected() > 0)
    }

    pub async fn totals(&self) -> Result<Totals> {
        Ok(sqlx::query_as(
            "SELECT (SELECT count(*) FROM users WHERE NOT is_team AND deleted_at IS NULL) AS users,
                    (SELECT count(*) FROM nodes WHERE NOT is_dir AND trashed_at IS NULL) AS files,
                    (SELECT coalesce(sum(size), 0)::bigint FROM nodes WHERE NOT is_dir) AS stored_bytes,
                    (SELECT count(*) FROM users WHERE is_admin AND NOT is_team AND deleted_at IS NULL) AS admins,
                    (SELECT count(*) FROM groups) AS groups,
                    (SELECT count(*) FROM users WHERE is_team AND deleted_at IS NULL) AS team_folders,
                    (SELECT count(*) FROM login_sessions) AS sessions,
                    (SELECT count(*) FROM oidc_providers) AS providers,
                    (SELECT count(*) FROM audit_events WHERE at >= $1) AS events_today,
                    (SELECT count(*) FROM audit_events WHERE at >= $1 AND outcome = 'fail') AS failures_today",
        )
        .bind(unix_now() - 86_400)
        .fetch_one(&self.db)
        .await?)
    }

    pub async fn set_remember_token(&self, id: i64, token: &str) -> Result<()> {
        let changed = sqlx::query("UPDATE users SET remember_token = $2 WHERE id = $1")
            .bind(id)
            .bind(token)
            .execute(&self.db)
            .await?;
        if changed.rows_affected() == 0 {
            return Err(Error::NotFound);
        }
        Ok(())
    }

    pub async fn find_by_username(&self, username: &str) -> Result<User> {
        Ok(
            sqlx::query_as("SELECT * FROM users WHERE lower(username) = lower($1) AND NOT is_team AND deleted_at IS NULL")
                .bind(username)
                .fetch_one(&self.db)
                .await?,
        )
    }

    pub async fn list(&self, search: &str, limit: i64, offset: i64) -> Result<Vec<User>> {
        Ok(sqlx::query_as(
            "SELECT * FROM users
             WHERE NOT is_team AND deleted_at IS NULL AND strpos(lower(concat_ws(' ', username, display_name, CASE WHEN email_confirmed THEN email END)), lower($1)) > 0
             ORDER BY lower(display_name), id LIMIT $2 OFFSET $3",
        )
        .bind(search)
        .bind(limit)
        .bind(offset)
        .fetch_all(&self.db)
        .await?)
    }

    pub async fn update(&self, id: i64, update: &UserUpdate) -> Result<User> {
        let mut tx = self.db.begin().await?;
        lock_admin_set(&mut tx).await?;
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
        .bind(&update.display_name)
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

    pub async fn change_password(
        &self,
        id: i64,
        password: String,
        change: PasswordBy,
    ) -> Result<EndedAccess> {
        let hash = hash_password(password).await?;
        let mut tx = self.db.begin().await?;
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
            PasswordBy::Owner { keep_apps: false } | PasswordBy::Administrator => {
                end_all(&mut tx, id).await?
            }
        };
        commit_rights(tx).await?;
        Ok(ended)
    }
}

pub async fn insert(homes: &dyn Homes, tx: &mut Tx, new: &NewUser, password: &str) -> Result<User> {
    let display_name = match new.display_name.trim() {
        "" => &new.username,
        name => name,
    };
    let c = tx.conn().await?;
    let is_held: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT FROM users WHERE email_confirmed AND lower(email) = lower($1))",
    )
    .bind(&new.username)
    .fetch_one(&mut *c)
    .await?;
    if is_held {
        return Err(Error::AlreadyExists(new.username.clone()));
    }
    let user: User = sqlx::query_as(
        "INSERT INTO users (username, display_name, email, password, is_admin, quota_bytes, created_at, email_confirmed)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $3::text IS NOT NULL) RETURNING *",
    )
    .bind(&new.username)
    .bind(display_name)
    .bind(new.email.as_deref().map(str::trim).filter(|email| !email.is_empty()))
    .bind(password)
    .bind(new.is_admin)
    .bind(new.quota_bytes)
    .bind(unix_now())
    .fetch_one(c)
    .await
    .map_err(|error| {
        let is_email = matches!(&error, sqlx::Error::Database(db) if db.constraint() == Some("users_email"));
        let culprit = if is_email { new.email.clone().unwrap_or_default() } else { new.username.clone() };
        Error::from(error).or_exists(&culprit)
    })?;

    homes.open(tx, user.id).await?;
    Ok(user)
}

async fn lock_admin_set(tx: &mut PgConnection) -> Result<()> {
    sqlx::query("SELECT pg_advisory_xact_lock($1)::text")
        .bind(ADMIN_SET_LOCK)
        .fetch_one(tx)
        .await?;
    Ok(())
}

async fn require_an_admin(tx: &mut PgConnection) -> Result<()> {
    let has_admin: bool =
        sqlx::query_scalar("SELECT EXISTS (SELECT FROM users WHERE is_admin AND NOT is_disabled)")
            .fetch_one(tx)
            .await?;
    if has_admin {
        Ok(())
    } else {
        Err(Error::invalid(
            "user",
            "the last administrator must stay active",
        ))
    }
}

pub fn validate_username(username: &str) -> Result<()> {
    let is_valid = (1..=64).contains(&username.len())
        && username.starts_with(|first: char| first.is_ascii_alphanumeric())
        && username
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"._-@".contains(&byte));
    if is_valid {
        Ok(())
    } else {
        Err(Error::invalid(
            "username",
            "use letters, digits, dots, dashes, underscores or @",
        ))
    }
}
