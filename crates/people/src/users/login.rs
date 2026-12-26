use acloud_base::passwords::verify_hash;

use super::{Credentials, User, Users};
use crate::identity::Policy;
use crate::person_named;
use acloud_base::{Error, Result};

const DECOY_HASH: &str = "$2b$12$EixZaYVK1fsbw1ZfbX3OXePaWxn96p36WQoeG6Lruj3vjPGga31lW";

#[derive(sqlx::FromRow)]
struct Login {
    #[sqlx(flatten)]
    user: User,
    password: String,
}

impl Users {
    pub async fn find_by_login(&self, login: &str) -> Result<User> {
        Ok(sqlx::query_as(concat!(
            "SELECT * FROM users WHERE id = ",
            person_named!("$1"),
            " AND NOT is_team AND deleted_at IS NULL"
        ))
        .bind(login)
        .fetch_one(&self.db)
        .await?)
    }

    pub async fn credentials_for_login(&self, login: &str) -> Result<Option<Credentials>> {
        Ok(sqlx::query_as(concat!(
            "SELECT * FROM users WHERE id = ",
            person_named!("$1"),
            " AND NOT is_disabled AND NOT is_team"
        ))
        .bind(login)
        .fetch_optional(&self.db)
        .await?)
    }

    pub async fn verify_password(&self, login: &str, password: &str) -> Result<User> {
        Ok(self.verify_login(login, password).await?.0)
    }

    pub async fn verify_login(&self, login: &str, password: &str) -> Result<(User, String)> {
        let found = sqlx::query_as(concat!(
            "SELECT * FROM users WHERE id = ",
            person_named!("$1"),
            " AND NOT is_disabled AND NOT is_team"
        ))
        .bind(login)
        .fetch_optional(&self.db)
        .await?;
        self.proven(found, password).await
    }

    pub async fn verify_password_of(&self, id: i64, password: &str) -> Result<User> {
        let found =
            sqlx::query_as("SELECT * FROM users WHERE id = $1 AND NOT is_disabled AND NOT is_team")
                .bind(id)
                .fetch_optional(&self.db)
                .await?;
        Ok(self.proven(found, password).await?.0)
    }

    async fn proven(&self, found: Option<Login>, password: &str) -> Result<(User, String)> {
        let usable = found
            .as_ref()
            .map(|login| login.password.as_str())
            .filter(|hash| hash.starts_with("$2"));
        let is_usable = usable.is_some();
        let hash = usable.unwrap_or(DECOY_HASH).to_owned();
        let is_valid = verify_hash(password.to_owned(), hash).await?;
        let login = found
            .filter(|_| is_valid && is_usable)
            .ok_or(Error::Unauthorized)?;
        let policy = Policy::new(self.db.clone());
        if policy.refuses_password(login.user.is_admin).await? {
            return Err(Error::Unauthorized);
        }
        Ok((login.user, login.password))
    }
}
